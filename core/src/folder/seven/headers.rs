//! Details headers on the 96 dpi Windows 7 Basic reference desktop.
use super::*;
use crate::desktop_icons::Arrange;

const COL: [usize; 4] = [0, 3, 2, 1];
const FILE: [&str; 4] = ["Name", "Date modified", "Type", "Size"];
const DRIVE: [&str; 4] = ["Name", "Type", "Total Size", "Free Space"];

impl FolderWindow {
    fn seven_column(&self, k: usize) -> usize {
        if self.files { COL[k] } else { k }
    }
    pub(in crate::folder) fn seven_header_click(&mut self, k: usize) {
        if k >= 4 || self.view.mode() != ViewMode::Details {
            return;
        }
        let by = self.view.details.sorts_by(self.seven_column(k));
        let (current, desc) = self.view.sorted();
        let reverse = if current == by { !desc } else { matches!(by, Arrange::Date | Arrange::Size) };
        self.view.sort(by, reverse);
        self.sorted_by_header = true;
        self.fit();
    }
    pub(super) fn seven_header_hit(&self, x: i32) -> Option<Part> {
        let mut edge = self.shown().x - self.scroll.0;
        for (k, width) in self.view.columns.iter().take(4).enumerate() {
            edge += width;
            if (x - edge).abs() <= 4 {
                return Some(Part::Divider(k));
            }
            if x < edge {
                return Some(Part::Header(k));
            }
        }
        None
    }
    pub(in crate::folder) fn seven_resize_column(&mut self, k: usize, x: i32) -> bool {
        let Some((i, _, last)) = self.divider_drag.as_mut() else { return false };
        if k != *i || k >= self.view.columns.len() {
            return false;
        }
        let mut widths = self.view.columns.clone();
        let next = (widths[k] + x - *last).clamp(32, 4096);
        if next == widths[k] {
            return false;
        }
        *last += next - widths[k];
        widths[k] = next;
        self.view.set_columns(&widths);
        self.fit();
        true
    }
    pub(in crate::folder) fn seven_fitted(&self, k: usize) -> i32 {
        let col = self.seven_column(k);
        let widest =
            (0..self.view.items.len()).map(|i| font().measure(&self.view.cell_text(i, col))).max().unwrap_or(0);
        let title = if self.files { FILE } else { DRIVE };
        (widest + if k == 0 { 31 } else { 16 }).max(font().measure(title[k]) + 25).min(4096)
    }
    pub(super) fn seven_headers(&self, fb: &mut Framebuffer, list: Rect, s: &Seven) {
        let mut x = list.x - self.scroll.0;
        let title = if self.files { FILE } else { DRIVE };
        let (by, desc) = self.view.sorted();
        for (k, &width) in self.view.columns.iter().take(4).enumerate() {
            let p = Part::Header(k);
            let (left, right) = (x.max(list.x), (x + width).min(list.right()));
            let hot = s.hot == Some(p) || self.pressed == Some(p) || self.divider_drag.is_some_and(|d| d.0 == k);
            if right > left && list.h >= 24 {
                if hot {
                    let down = self.pressed == Some(p);
                    for dy in 0..24 {
                        let c = if down {
                            match dy {
                                0 | 23 => 0xc0cbd9,
                                1 => 0xd7dee7,
                                2 => 0xebeef2,
                                _ => 0xf6f7f8,
                            }
                        } else {
                            match dy {
                                0 => 0xfdfeff,
                                1..=5 => 0xf2f7fc,
                                6..=12 => 0xf1f6fb,
                                13..=17 => 0xf0f5fa,
                                18..=21 => 0xeff3f9,
                                22 => 0xfcfdfe,
                                _ => 0xe3e8ee,
                            }
                        };
                        fb.hline(left, list.y + dy, right - left, 0xff000000 | c);
                    }
                    fb.vline(left, list.y, 24, if down { 0xffbbc9db } else { 0xffdfe8f4 });
                }
                if x + width < list.right() {
                    fb.vline(x + width, list.y + 1, 20, 0xffe5eaf5);
                }
                if x >= left && right - x > 16 {
                    let room = Rect::new(x + 8, list.y + 5, right - x - 14, 16);
                    crate::kit_letters::cell(fb, font(), room, title[k], 0xff4c607a);
                }
                let mid = x + width / 2 + if k == 0 { 6 } else { 0 };
                if self.view.details.sorts_by(self.seven_column(k)) == by && mid - 3 >= left && mid + 3 < right {
                    arrow(fb, mid - 3, list.y + 1, desc);
                }
            }
            x += width;
        }
    }
}

// The two directions have different highlights. Keep the exact seven-pixel marks
// at 100% and redraw their sloping sides in the same logical box at higher DPI.
fn arrow(fb: &mut Framebuffer, x: i32, y: i32, down: bool) {
    let colors = if down {
        [
            0x3c5e72, 0x629ab9, 0x70a9c6, 0x72abca, 0x83bad9, 0x95c6e0, 0x9ac7e0, 0x528bab, 0x73b2d8, 0x99d0ee,
            0xb3dbf1, 0xc4e3f4, 0x67acd3, 0xa6d8f3, 0xc4e3f4, 0x9acbe6,
        ]
    } else {
        [
            0x406274, 0x3c5e72, 0x569bc0, 0x5e88a1, 0x3c596c, 0x6196b6, 0x86c8eb, 0x91cbec, 0x9ab6c5, 0x435f6f,
            0x87b1c5, 0xbae2f4, 0xb5ddf2, 0xc4e3f4, 0xcae6f5, 0xc3e4f5,
        ]
    };
    if crate::kit_letters::picturing() {
        let mut pixels = Vec::with_capacity(448);
        for v in 0..16 {
            let row = if down { 15 - v } else { v };
            let radius = row as f32 * 0.94;
            for u in 0..28 {
                let offset = u as f32 - 13.5;
                let coverage = (radius + 0.5 - offset.abs()).clamp(0., 1.);
                let r = (row / 4) as usize;
                let j = ((offset / 4.).round() as i32).clamp(-(r as i32), r as i32);
                let index = if down { 16 - (r + 1) * (r + 1) } else { r * r };
                let rgb = colors[index + (r as i32 + j) as usize];
                let ch = |n| (((rgb >> n) & 255u32) as f32 * coverage).round() as u32;
                pixels.push(((255. * coverage).round() as u32) << 24 | ch(16) << 16 | ch(8) << 8 | ch(0));
            }
        }
        crate::kit_letters::note_master(fb, Rect::new(x, y, 7, 4), &Icon { width: 28, height: 16, pixels });
    } else {
        let mut c = colors.into_iter();
        for v in 0..4 {
            let r = if down { 3 - v } else { v };
            for u in 3 - r..=3 + r {
                fb.set(x + u, y + v, 0xff000000 | c.next().unwrap());
            }
        }
    }
}
