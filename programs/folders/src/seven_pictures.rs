//! The folders program has its own address space. Keep just the current screens'
//! requests here, using the same picture-store retry policy as Quick Search.
//! No shell call is made while the store is locked. A stale result can never be
//! attached to a reused row number, a different file revision or a new size.
use super::*;
use bevel_core::{
    fb::Icon,
    folder::seven::pictures::Ready,
    picture_store::{self, State},
};
use std::{
    collections::HashSet,
    sync::{Condvar, LazyLock, Once},
    time::Instant,
};
use windows_sys::Win32::UI::WindowsAndMessaging::WM_TIMER;

pub(super) const READY: usize = 0x753;

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
struct Key {
    path: String,
    modified: u64,
    bytes: u64,
    side: i32,
}

impl Key {
    fn from(item: &Item, side: i32) -> Self {
        Self { path: item.id.clone(), modified: item.modified, bytes: item.size, side }
    }
}

struct Entry {
    state: State,
    at: Instant,
    icon: Option<Arc<Icon>>,
}

impl Entry {
    fn state(&self) -> State {
        match self.state {
            State::Missing { tries, .. } => State::Missing { tries, since: self.at.elapsed() },
            other => other,
        }
    }
}

#[derive(Default)]
struct Store {
    wanted: HashMap<usize, Vec<Key>>,
    known: HashMap<Key, Entry>,
    notified: HashSet<usize>,
}

impl Store {
    fn set(&mut self, window: usize, keys: Vec<Key>) -> bool {
        if self.wanted.get(&window) == Some(&keys) || (keys.is_empty() && !self.wanted.contains_key(&window)) {
            return false;
        }
        if keys.is_empty() {
            self.wanted.remove(&window);
            self.notified.remove(&window);
        } else {
            self.wanted.insert(window, keys);
        }
        let keep: HashSet<_> = self.wanted.values().flatten().collect();
        self.known.retain(|key, _| keep.contains(key));
        true
    }

    fn next(&self) -> Option<Key> {
        self.wanted
            .values()
            .flatten()
            .filter(|key| picture_store::needs_read(self.known.get(key).map_or(State::Unread, Entry::state)))
            .min_by_key(|key| key.path.starts_with(r"\\"))
            .cloned()
    }

    fn finish(&mut self, key: Key, icon: Option<Icon>) -> Vec<usize> {
        let mut notify = Vec::new();
        let mut still_needed = false;
        for (&window, keys) in &self.wanted {
            if keys.contains(&key) {
                still_needed = true;
                if icon.is_some() && self.notified.insert(window) {
                    notify.push(window);
                }
            }
        }
        if still_needed {
            let state =
                picture_store::after_read(self.known.get(&key).map_or(State::Unread, Entry::state), icon.is_some());
            self.known.insert(key, Entry { state, at: Instant::now(), icon: icon.map(Arc::new) });
        }
        notify
    }
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(Mutex::default);
static WAKE: Condvar = Condvar::new();
static START: Once = Once::new();

pub(super) fn forget(hwnd: HWND) {
    if let Ok(mut s) = STORE.lock() {
        s.set(hwnd as usize, Vec::new());
    }
}

pub(super) fn take() -> bool {
    let Some(hwnd) = kit::hwnd::<FolderHost>() else { return false };
    STORE.lock().is_ok_and(|mut store| store.notified.remove(&(hwnd as usize)))
}

pub(super) fn request(window: usize, side: i32, items: &[(usize, &Item)]) -> Ready {
    let mut ready = Ready::new();
    let Ok(mut s) = STORE.lock() else { return ready };
    let mut keys = Vec::with_capacity(items.len());
    for &(i, item) in items {
        let key = Key::from(item, side);
        if let Some(icon) = s.known.get(&key).and_then(|entry| entry.icon.as_ref()) {
            ready.insert(i, icon.clone());
        }
        keys.push(key);
    }
    let changed = s.set(window, keys);
    drop(s);
    if changed && !items.is_empty() {
        START.call_once(|| {
            if bevel_winkit::worker::spawn("Explorer pictures", reader).is_err() {
                log("folders: could not start the picture reader");
            }
        });
        WAKE.notify_one();
    }
    ready
}

fn reader() {
    bevel_winkit::com::init();
    loop {
        let key = {
            let Ok(mut store) = STORE.lock() else { return };
            loop {
                if let Some(key) = store.next() {
                    break key;
                }
                let retry = store
                    .known
                    .values()
                    .any(|e| matches!(e.state,State::Missing{tries,..} if tries<picture_store::TRIES));
                if retry {
                    let Ok((s, _)) = WAKE.wait_timeout(store, picture_store::RETRY_AFTER) else { return };
                    store = s;
                } else {
                    let Ok(s) = WAKE.wait(store) else { return };
                    store = s;
                }
            }
        };
        let pic = shell::largest_file_icon(&key.path).map(|p| p.downscaled(key.side));
        let Ok(mut store) = STORE.lock() else { return };
        let windows = store.finish(key, pic);
        drop(store);
        for window in windows {
            // SAFETY: the message contains no pointers. The receiving window
            // checks that it still has a pending result before repainting.
            if unsafe { PostMessageW(window as HWND, WM_TIMER, READY, 0) } == 0
                && let Ok(mut s) = STORE.lock()
            {
                s.notified.remove(&window);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coalesce_requests_and_reject_a_late_result_at_another_size() {
        let mut store = Store::default();
        let key = Key { path: r"D:\Home\Tool.exe".into(), modified: 1, bytes: 10, side: 32 };
        let big = Key { side: 192, ..key.clone() };
        let icon = || Some(Icon { width: 1, height: 1, pixels: vec![0xff123456] });
        store.set(1, vec![key.clone()]);
        store.set(2, vec![key.clone()]);
        let first = store.next().unwrap();
        store.set(1, vec![big.clone()]);
        assert_eq!(store.finish(first, icon()), vec![2]);
        assert_eq!(store.next(), Some(big.clone()));
        store.set(2, Vec::new());
        assert!(store.known.is_empty());
        store.set(1, vec![Key { modified: 2, ..big.clone() }]);
        assert!(store.finish(big, icon()).is_empty());
        let current = store.next().unwrap();
        assert_eq!(current.modified, 2);
        assert!(store.finish(current, None).is_empty());
        assert_eq!(store.next(), None);
        store.set(1, Vec::new());
        assert!(store.known.is_empty());
    }
}
