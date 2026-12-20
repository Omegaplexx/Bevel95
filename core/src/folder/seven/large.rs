//! Large icons have their own 96-pixel art box. Never stretch the 16-pixel Details pictures.
use super::*;
use crate::art::{Look, Pic, pic_exactly};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

const FILES: Pic = pic_exactly::<1048576>("seven/folder-large", Look::Win7);
const DRIVES: Pic = pic_exactly::<55296>("seven/folder-drives", Look::Win7);
const DRIVE_MASTERS: Pic = pic_exactly::<1572864>("seven/folder-drives-hd", Look::Win7);

thread_local! {
    static STOCK: RefCell<HashMap<(usize, i32), Arc<Icon>>> = RefCell::new(HashMap::new());
}

pub(super) fn stock(index: usize, side: i32) -> Arc<Icon> {
    STOCK.with(|store| {
        let mut store = store.borrow_mut();
        if store.len() >= 24 && !store.contains_key(&(index, side)) {
            store.clear();
        }
        store
            .entry((index, side))
            .or_insert_with(|| {
                if index >= 4 && side == 48 {
                    let at = (index - 4) * 9216;
                    return Arc::new(crate::luna::icon_of(&DRIVES.bytes()[at..at + 9216], 48));
                }
                let (bytes, n) = if index >= 4 { (DRIVE_MASTERS.bytes(), index - 4) } else { (FILES.bytes(), index) };
                let src = &bytes[n * 262144..(n + 1) * 262144];
                let mut rgba = src.to_vec();
                for p in rgba.as_chunks_mut::<4>().0 {
                    let a = u16::from(p[3]);
                    for v in &mut p[..3] {
                        *v = ((u16::from(*v) * a + 127) / 255) as u8;
                    }
                }
                let pm = crate::seven4::sample(&rgba, 256, Rect::new(0, 0, 256, 256), side, side);
                Arc::new(aero::straight(Icon { width: side, height: side, pixels: pm.px }))
            })
            .clone()
    })
}

pub(super) fn highlight(fb: &mut Framebuffer, r: Rect, active: bool, chosen: bool) {
    if chosen && active {
        fb.frame(r, 0xff7da2ce, 0xff7da2ce);
        fb.frame(r.inset(1, 1, 1, 1), 0xffebf4fd, 0xffdbeafd);
        for y in 2..r.h - 2 {
            let t = ((y - 2) * 256 / (r.h - 5)) as u32;
            fb.hline(r.x + 2, r.y + y, r.w - 4, crate::aero_motion::mix(0xffdcebfc, 0xffc1dbfc, t));
        }
    } else if chosen {
        selected(fb, r, active);
    } else {
        fb.frame(r, 0xffb8d6fb, 0xffb8d6fb);
        for y in 1..r.h - 1 {
            fb.fill(
                Rect::new(r.x + 1, r.y + y, r.w - 2, 1),
                crate::aero_motion::mix(0xfffafcfd, 0xffebf3fd, (y * 256 / r.h) as u32),
            );
        }
    }
}

impl FolderWindow {
    pub(super) fn seven_large_files(&self, fb: &mut Framebuffer, list: Rect, s: &Seven, ready: &pictures::Ready) {
        if list.w <= 0 || list.h <= 0 {
            return;
        }
        let mut tmp = Framebuffer::new(list.w, list.h, 0xfffcfcfc);
        let edit = self.view.renaming();
        let font = font();
        for i in self.view.visible_items(list) {
            let item = &self.view.items[i];
            let mut c = self.view.cell(i);
            c.x -= list.x;
            c.y -= list.y;
            let r = Desktop::large_selection(c);
            let chosen = self.view.is_selected(i);
            if chosen || s.hot_item == Some(i) {
                highlight(&mut tmp, r, self.active, chosen);
            }
            let mut icon = self.view.icon_rect(i);
            icon.x -= list.x;
            icon.y -= list.y;
            if let Some(pic) = ready.get(&i) {
                pictures::draw(&mut tmp, icon, pic);
            } else {
                crate::kit_letters::stock_picture(&mut tmp, icon, pictures::large(item).unwrap_or(2), stock);
            }
            if edit != Some(i) {
                let text = font.elide(&item.name, r.w - 4);
                let width = font.measure(&text);
                // The cell reaches to the selection's inner edge: at the final size Segoe UI's sheet is
                // a few per cent wider than the 1x letters times the size, and a room only as wide
                // as the 1x line would cut a name that fits the selection with "..." there.
                let x = r.x + (r.w - width) / 2;
                let bounds = Rect::new(x, icon.bottom(), (r.right() - 2 - x).max(width + 2), 16);
                crate::kit_letters::cell(&mut tmp, font, bounds, &text, 0xff000000);
            }
        }
        fb.blit(&tmp, list.x, list.y);
    }
}
