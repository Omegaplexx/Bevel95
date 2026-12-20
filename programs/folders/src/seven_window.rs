//! Windows 7 folder dress. Windows and file work still go through FolderHost.
use super::*;
use bevel_core::aero_controls::Glass;
use bevel_core::fb::{Framebuffer, Rect};
use bevel_core::folder::seven::{self, Destination, Hit};
use bevel_core::scale::Scale;
use bevel_core::seven::glass::{self, Colorization};
use bevel_winkit::magnifier;
use std::sync::{OnceLock, mpsc};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetWindowRect, IsIconic, IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, WM_TIMER,
};

#[derive(Clone, Copy, PartialEq)]
struct Style {
    color: Colorization,
    aero: bool,
    transparent: bool,
}
thread_local! {
 static STYLE: Cell<Option<Style>>=const{Cell::new(None)};
}

pub(super) fn settings() -> (Era, Look, Option<look::FolderTabs>) {
    let (era, mut look, tabs, style) = look::folder_settings();
    let Some((color, aero, transparent)) = style else {
        STYLE.set(None);
        return (era, look, tabs);
    };
    STYLE.set(Some(Style { color, aero, transparent }));
    look.theme = &bevel_core::theme::WIN7_DIALOGS;
    look.regular = bevel_core::text::segoe(12, false).clone();
    look.bold = bevel_core::text::segoe(12, true).clone();
    (Era::Win2000, look, Some((tabs::Place::Off, tabs::CloseAt::End)))
}

pub(super) fn dress(form: &mut FolderWindow, place: Place) {
    let frame = STYLE.get().map(|st| {
        let (w, h) = form.size_now();
        Glass {
            glass: Framebuffer::new(w, h, st.color.opaque()),
            at: (0, 0),
            screen: (w, h),
            basic: !st.aero,
            vista: false,
            active: true,
        }
    });
    form.set_seven(frame, place);
}

pub(super) fn click(hwnd: HWND, hit: Hit) {
    if hit == Hit::Refresh {
        run(hwnd, Command::Shared(D::Refresh), false);
        return;
    }
    let mut dest = None;
    let mut read = None;
    kit::update::<FolderHost>(|h| {
        dest = h.form.seven_destination(hit, &h.history);
        if let Some(path) = h.form.seven_waiting() {
            read = Some((h.form.era, path.to_owned()));
        }
    });
    if let Some((era, path)) = read {
        read_tree_rows(hwnd, era, vec![path], OpenedBy::Breadcrumb);
    }
    match dest {
        Some(Destination::Place(p)) => navigate(hwnd, Some(Shows::of_place(&p)), Go::New),
        Some(Destination::Back(steps)) => navigate(hwnd, None, Go::Back(steps)),
        Some(Destination::Forward(steps)) => navigate(hwnd, None, Go::Forward(steps)),
        None => {}
    }
}

pub(super) fn children(h: &mut FolderHost, id: &str, rows: Option<Vec<NodeSpec>>) {
    if h.form.seven_waiting() != Some(id) {
        return;
    }
    let folders = rows
        .unwrap_or_default()
        .into_iter()
        .filter_map(|node| {
            let place = match node.kind {
                NodeKind::Folder | NodeKind::Drive(_) | NodeKind::PlaceFolder => Place::Folder(node.id),
                NodeKind::MyComputer => Place::MyComputer,
                NodeKind::RecycleBin => Place::RecycleBin,
                _ => return None,
            };
            Some((node.name, place))
        })
        .collect();
    h.form.seven_children(id, folders);
}

pub(super) const ARROWS: usize = 0x752;

/// Called only by the existing tree reader, off the window thread. Known
/// folders can be redirected to a server. The list of targets is read once
/// per pane, and no drive is queried until its section is opened.
pub(super) fn pane_rows(era: Era, id: &str) -> Option<Vec<NodeSpec>> {
    use bevel_core::folder::seven::navigation::{LINKS, NET, PC, TARGETS};
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Links, FOLDERID_Music, FOLDERID_Pictures,
        FOLDERID_PublicDocuments, FOLDERID_PublicMusic, FOLDERID_PublicPictures, FOLDERID_PublicVideos, FOLDERID_Videos,
    };
    if id == LINKS {
        let folders = [
            FOLDERID_Links, FOLDERID_Downloads, FOLDERID_Documents, FOLDERID_Music, FOLDERID_Pictures,
            FOLDERID_Videos, FOLDERID_PublicDocuments, FOLDERID_PublicMusic, FOLDERID_PublicPictures, FOLDERID_PublicVideos,
        ];
        return Some(TARGETS.into_iter().zip(folders).filter_map(|(key, guid)| {
            let path = shell::known_folder(&guid)?;
            Some(NodeSpec { id: path.to_string_lossy().into_owned(), name: key.into(),
                kind: NodeKind::PlaceFolder, has_rows: false, hidden: false })
        }).collect());
    }
    if !matches!(id, PC | NET) {
        return tree_rows(era, id);
    }
    let snapshot = read_my_computer(era, true);
    // Network can show known mappings without running network discovery.
    // Its links have distinct ids from the same drives under Computer.
    Some(snapshot.items.into_iter().filter_map(|item| {
        let Picture::Art(Art::Drive(kind)) = item.picture else { return None };
        if id == NET && kind != DriveKind::Network { return None; }
        if matches!(kind, DriveKind::Floppy | DriveKind::Floppy525 | DriveKind::CdRom | DriveKind::Removable)
            && !snapshot.spaces.contains_key(&item.id) { return None; }
        let path = if id == NET { format!("::7-share:{}", item.id) } else { item.id };
        Some(NodeSpec { id: path, name: item.name, kind: NodeKind::Drive(kind), has_rows: id == PC, hidden: false })
    }).collect())
}

// One worker for the process. Keep at most the latest request per live window,
// and deliver only a matching generation, including when an HWND is reused.
pub(super) const READY: usize = 0x751;
#[derive(Clone, Copy)]
struct Request {
    epoch: u64,
    at: Rect,
    monitor: Rect,
    scale: Scale,
    style: Style,
    size: (i32, i32),
}
struct Work {
    hwnd: usize,
    epoch: u64,
    want: Option<Request>,
    queued: bool,
    done: Option<Glass>,
}
static WORK: Mutex<Vec<Work>> = Mutex::new(Vec::new());
static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static READER: OnceLock<mpsc::Sender<usize>> = OnceLock::new();

pub(super) fn forget(hwnd: HWND) {
    if let Ok(mut work) = WORK.lock() {
        work.retain(|w| w.hwnd != hwnd as usize);
    }
}

pub(super) fn refresh(hwnd: HWND) {
    let Some(st) = STYLE.get().filter(|s| s.aero && s.transparent) else {
        forget(hwnd);
        return;
    };
    let Some(look) = kit::look_of::<FolderHost>() else {
        return;
    };
    let Some(size) = kit::with::<FolderHost, _>(|h| h.form.size_now()) else {
        return;
    };
    let mut r = RECT::default();
    // SAFETY: a live folder window, its current monitor, and initialized output structures.
    let monitor = unsafe {
        if IsIconic(hwnd) != 0 || GetWindowRect(hwnd, &mut r) == 0 {
            return;
        }
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m) == 0 {
            return;
        }
        m.rcMonitor
    };
    let rect = |r: RECT| Rect::new(r.left, r.top, rect_w(&r), rect_h(&r));
    let at = rect(r);
    if at.w <= 0 || at.h <= 0 {
        return;
    }
    let id = hwnd as usize;
    let Ok(mut all) = WORK.lock() else {
        return;
    };
    let k = all.iter().position(|w| w.hwnd == id).unwrap_or_else(|| {
        all.push(Work { hwnd: id, epoch: NEXT.fetch_add(1, Ordering::Relaxed), want: None, queued: false, done: None });
        all.len() - 1
    });
    let w = &mut all[k];
    w.want = Some(Request { epoch: w.epoch, at, monitor: rect(monitor), style: st, scale: look.scale, size });
    if !w.queued {
        let tx = READER.get_or_init(|| {
            let (tx, rx) = mpsc::channel();
            if bevel_winkit::worker::spawn("folder glass", move || reader(rx)).is_err() {
                log("folders: could not start Aero glass");
            }
            tx
        });
        w.queued = tx.send(id).is_ok();
    }
}

pub(super) fn take(host: &mut FolderHost) -> bool {
    let Some(hwnd) = kit::hwnd::<FolderHost>() else {
        return false;
    };
    let Some(g) = WORK.lock().ok().and_then(|mut all| all.iter_mut().find(|w| w.hwnd == hwnd as usize)?.done.take())
    else {
        return false;
    };
    if host.form.size_now() != (g.glass.width, g.glass.height) || !host.form.is_seven() {
        return false;
    }
    host.form.seven_glass(g);
    true
}

fn reader(rx: mpsc::Receiver<usize>) {
    let mut last: Option<std::time::Instant> = None;
    let mut previous = 0;
    while let Ok(id) = rx.recv() {
        if let Some(at) = last {
            std::thread::sleep(Duration::from_millis(50).saturating_sub(std::time::Instant::now().duration_since(at)));
        }
        let Some(job) = WORK.lock().ok().and_then(|mut all| {
            let w = all.iter_mut().find(|w| w.hwnd == id)?;
            w.queued = false;
            w.want.take()
        }) else {
            continue;
        };
        last = Some(std::time::Instant::now());
        // SAFETY: dispatch only the magnifier worker's own messages. No reads of hidden windows.
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
            if IsIconic(id as HWND) != 0 || IsWindowVisible(id as HWND) == 0 {
                continue;
            }
        }
        // A reused magnifier can show the previous exclusion list briefly.
        if previous != job.epoch {
            magnifier::forget_readers();
            previous = job.epoch;
        }
        let Some(g) = behind(id as HWND, job) else {
            continue;
        };
        let Ok(mut all) = WORK.lock() else {
            continue;
        };
        if let Some(w) = all.iter_mut().find(|w| w.hwnd == id && w.epoch == job.epoch) {
            w.done = Some(g);
            // SAFETY: a notification without pointers, consumed by this same window only.
            unsafe {
                PostMessageW(id as HWND, WM_TIMER, READY, 0);
            }
        }
    }
}

fn behind(hwnd: HWND, job: Request) -> Option<Glass> {
    let Request { at, monitor, scale: s, style, size: (w, h), .. } = job;
    let color = style.color;
    let mut out = Framebuffer::new(w, h, color.opaque());
    // Restrict each read to a strip plus the blur radius. Even on a maximized window
    // the worker never copies a screenful of files to get at eight pixels on each side.
    let top = seven::TOP.min(h);
    let edge = 8.min(w / 2).min((h - top).max(0));
    let pad = s.len(glass::REACH_X.max(glass::REACH_Y)) + 4;
    for r in [
        Rect::new(0, 0, w, top),
        Rect::new(0, h - edge, w, edge),
        Rect::new(0, top, edge, h - top - edge),
        Rect::new(w - edge, top, edge, h - top - edge),
    ] {
        if r.w <= 0 || r.h <= 0 {
            continue;
        }
        let (x, y) = (at.x + s.at(r.x), at.y + s.at(r.y));
        let (left, t) = ((x - pad).max(monitor.x), (y - pad).max(monitor.y));
        let read = Rect::new(
            left,
            t,
            (x + s.len(r.w) + pad).min(monitor.right()) - left,
            (y + s.len(r.h) + pad).min(monitor.bottom()) - t,
        );
        if read.w <= 0 || read.h <= 0 {
            continue;
        }
        let source = magnifier::read_behind(hwnd, read)?;
        let piece = glass::glass_enlarged(&source, (x - left, y - t), r.w, r.h, s, &color);
        out.blit(&piece, r.x, r.y);
    }
    Some(Glass {
        glass: out,
        at: (s.old(at.x - monitor.x), s.old(at.y - monitor.y)),
        screen: (s.old(monitor.w), s.old(monitor.h)),
        active: true,
        basic: false,
        vista: false,
    })
}
