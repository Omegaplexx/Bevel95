//! Computer uses the shared drive snapshot, including its free-space readings.
//! Nothing here asks a drive for a label or polls for new media.
use super::*;
use crate::desktop_art::Art;
use crate::desktop_icons::Group;
use crate::folder::art::DriveKind;

pub(super) fn drive_art(item: &Item) -> Option<usize> {
    let Picture::Art(Art::Drive(kind)) = item.picture else { return None };
    Some(match kind {
        DriveKind::Fixed if item.id.get(..2).is_some_and(|root| root.eq_ignore_ascii_case("C:")) => 4,
        DriveKind::Fixed | DriveKind::RamDisk => 5,
        DriveKind::Floppy | DriveKind::Floppy525 => 6,
        DriveKind::CdRom => 7,
        DriveKind::Removable => 8,
        DriveKind::Network => 9,
    })
}

fn size(bytes: u64) -> String {
    let mut label = status::size(bytes);
    if bytes >= 1000 {
        label.insert(label.len() - 2, ' ');
    }
    label
}

fn bar(fb: &mut Framebuffer, r: Rect, space: Space) {
    if crate::kit_letters::picturing() {
        crate::kit_letters::stock_picture(fb, r, gauge::fraction(space), gauge::picture);
        return;
    }
    // Keep the original pixel mode and its 1x reference unchanged.
    let used = space.capacity.saturating_sub(space.free);
    let width = ((u128::from(used) * r.w as u128 + u128::from(space.capacity) / 2) / u128::from(space.capacity)) as i32;
    let warning = space.free < space.capacity / 10;
    // The measured trough and the two sides of the gloss. The highlight
    // follows the width of the used space, including on very small drives.
    let edge =
        [0x54cdea, 0x3fc0e5, 0x3bb8de, 0x31add2, 0x2da4c9, 0x2b9fc3, 0x01536d, 0x015773, 0x015a79, 0x035e81, 0x0d86a3];
    let middle =
        [0x60d9f6, 0x69dcf7, 0x63d8f2, 0x55cce6, 0x4dc6e0, 0x4bc4de, 0x01839d, 0x0286a1, 0x0689a4, 0x098ca7, 0x0f88a5];
    fb.hline(r.x + 2, r.y, r.w - 4, 0xffb2b2b2);
    fb.hline(r.x + 2, r.bottom() - 1, r.w - 4, 0xff8c8c8c);
    for (i, (&a, b)) in edge.iter().zip(middle).enumerate() {
        let y = r.y + 1 + i as i32;
        let trough = match i {
            0 => 0xfff2f2f2,
            10 => 0xffe1e1e1,
            _ => 0xfffbfbfb,
        };
        fb.hline(r.x, y, r.w, trough);
        fb.set(r.x, y, 0xff999999);
        fb.set(r.right() - 1, y, 0xff999999);
        for dx in 0..width {
            let d = dx.min(width - 1 - dx);
            let t = (d * 512 / width).min(256) as u32;
            let color = crate::aero_motion::mix(a | 0xff000000, b | 0xff000000, t * (512 - t) / 256);
            let ink = if warning { 0xff000000 | ((color & 255) << 16) | (((color >> 16) & 255) * 257) } else { color };
            fb.set(r.x + dx, y, ink);
        }
    }
}

impl FolderWindow {
    pub(super) fn seven_drives(&self, fb: &mut Framebuffer, list: Rect, s: &Seven) {
        if list.w <= 0 || list.h <= 0 {
            return;
        }
        let mut tmp = Framebuffer::new(list.w, list.h, 0xfffcfcfc);
        let title = crate::text::segoe(15, false);
        let origin = self.view.area();
        for &(row, group) in &self.view.tile_heads {
            let x = origin.x - list.x;
            let y = origin.y - list.y + row;
            if y + 20 < 0 || y >= list.h {
                continue;
            }
            let count = self.view.items.iter().filter(|it| Group::of(it) == group).count();
            let name = match group {
                Group::Network => "Network Location",
                Group::Files => "Folders",
                _ => group.title(),
            };
            let text = format!("{name} ({count})");
            let start = x + 22 + title.measure(&text) + 8;
            if start < list.w - 7 {
                tmp.hline(start, y + 10, list.w - 7 - start, 0xffe1e1e1);
            }
            for i in 0..6 {
                tmp.hline(x + 14 - i, y + 6 + i, i + 1, 0xff333333);
            }
            crate::kit_letters::group_title(&mut tmp, x + 22, y, &text, 0xff1e3287);
        }
        for i in self.view.visible_items(list) {
            let it = &self.view.items[i];
            let mut c = self.view.cell(i);
            c.x -= list.x;
            c.y -= list.y;
            let selected = self.view.is_selected(i);
            if selected || s.hot_item == Some(i) {
                large::highlight(&mut tmp, c, self.active, selected);
            }
            let index = drive_art(it).unwrap_or(0);
            let mut icon = self.view.icon_rect(i);
            icon.x -= list.x;
            icon.y -= list.y;
            crate::kit_letters::stock_picture(&mut tmp, icon, index, large::stock);
            let space = self.spaces.get(&it.id).copied().filter(|s| s.capacity > 0);
            let x = c.x + 56;
            let y = c.y + if space.is_some() { 1 } else { 18 };
            let name = it.name.replace("3½ Floppy (", "Floppy Disk Drive (").replace("Compact Disc (", "CD Drive (");
            crate::kit_letters::cell(&mut tmp, font(), Rect::new(x, y, 189, 16), &name, 0xff000000);
            if let Some(space) = space {
                bar(&mut tmp, Rect::new(x, c.y + 19, 189, 13), space);
                let text = format!("{} free of {}", size(space.free), size(space.capacity));
                crate::kit_letters::cell(&mut tmp, font(), Rect::new(x, c.y + 33, 189, 16), &text, 0xff666666);
            }
        }
        fb.blit(&tmp, list.x, list.y);
    }
}
