//! The host supplies only pictures for the visible rows. Its callback looks in
//! memory and signals a reader. Never look up a path from the window thread.
use super::*;
use std::sync::Arc;

pub type Ready = HashMap<usize, Arc<Icon>>;
pub type Request = fn(usize, i32, &[(usize, &Item)]) -> Ready;

#[derive(Clone, Debug)]
pub(super) struct Reader {
    window: usize,
    scale: crate::scale::Scale,
    request: Request,
}

/// Use the file name, including its real extension. Windows can hide
/// extensions, localise labels or show a shortcut with a document name.
pub(super) fn small(item: &Item) -> Option<i32> {
    if item.shortcut {
        return None;
    }
    if history::is_root(&item.id) {
        return Some(4);
    }
    if item.folder {
        return Some(1);
    }
    let ext = std::path::Path::new(&item.id).extension()?.to_str()?;
    if ["txt", "log"].iter().any(|s| ext.eq_ignore_ascii_case(s)) {
        Some(5)
    } else if ["mp3", "wav"].iter().any(|s| ext.eq_ignore_ascii_case(s)) {
        Some(6)
    } else if ["mp4", "avi"].iter().any(|s| ext.eq_ignore_ascii_case(s)) {
        Some(7)
    } else if ["jpg", "jpeg", "bmp", "png"].iter().any(|s| ext.eq_ignore_ascii_case(s)) {
        Some(8)
    } else {
        None
    }
}

pub(super) fn large(item: &Item) -> Option<usize> {
    if let Some(index) = computer::drive_art(item) {
        return Some(index);
    }
    match small(item)? {
        1 => Some(0),
        5 => Some(1),
        8 => Some(3),
        _ => None,
    }
}

fn personal(item: &Item, big: bool) -> bool {
    if item.folder || !matches!(item.picture, Picture::Own(_) | Picture::Shell(_) | Picture::Kind(_)) {
        return false;
    }
    // The type-specific 7 pictures are deliberate, even if today's Windows
    // associates a different program with these file types.
    if big { large(item).is_none() } else { small(item).is_none() }
}

impl FolderWindow {
    pub fn seven_picture_reader(&mut self, window: usize, scale: crate::scale::Scale, request: Request) {
        if let Some(s) = self.seven.as_mut() {
            s.reader = Some(Reader { window, scale, request });
        }
    }

    pub(super) fn file_pictures(&self, s: &Seven, list: Rect) -> Ready {
        let Some(reader) = &s.reader else { return Ready::new() };
        let large = self.view.mode() == ViewMode::Large;
        let mut visible = Vec::new();
        let mut side = 0;
        let sharp = crate::kit_letters::picturing();
        if large || (sharp && self.view.mode() == ViewMode::Details) {
            side = if large { 96 } else { 16 };
            if sharp {
                side = reader.scale.len(side);
            }
            for i in self.view.visible_items(list) {
                let item = &self.view.items[i];
                if personal(item, large) {
                    visible.push((i, item));
                }
            }
        }
        (reader.request)(reader.window, side, &visible)
    }
}

pub(super) fn draw(fb: &mut Framebuffer, r: Rect, pic: &Icon) {
    if !crate::kit_letters::note_picture(fb, r.x, r.y, r.w, r.h, pic) {
        fb.draw_icon(pic, r.x, r.y);
    }
}
