//! Classic caption geometry uses the same painter as Hearts.
use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::scale::{Scale, Way};
use bevel_core::text::{Font, Fonts};
use bevel_core::theme::{self, Depth, Era};
use bevel_core::window::{self, ButtonLook, Frame, TitleButton};
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Appearance {
    pub era: Era,
    pub seven: bool,
    pub depth: Depth,
    pub size: Option<Scale>,
    pub way: Way,
}
impl Default for Appearance {
    fn default() -> Self {
        Self { era: Era::Win98, seven: false, depth: Depth::TrueColor, size: None, way: Way::Even }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CaptionButton {
    pub kind: TitleButton,
    pub rect: Rect,
    pub enabled: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub top: i32,
    pub left: i32,
    pub right: i32,
    pub bottom: i32,
    pub dpi: u32,
    pub title: String,
    pub style: u32,
    pub maximized: bool,
    pub active: bool,
    pub controls: Vec<CaptionButton>,
    pub icon: Option<Arc<Icon>>,
    pub appearance: Appearance,
    pub caption_scale: Scale,
    pub visible: Option<Rect>,
}
pub fn scale(at: &Layout) -> Scale {
    at.caption_scale
}
pub fn presentation(native: &Layout) -> Layout {
    let mut at = native.clone();
    if native.maximized {
        if let Some(visible) = native.visible {
            at.x += visible.x;
            at.y += visible.y;
            at.width = visible.w;
            at.height = visible.h;
            at.top = (native.top - visible.y).max(1);
            at.left = 0;
            at.right = 0;
            at.bottom = 0;
            for b in &mut at.controls {
                b.rect.x -= visible.x;
                b.rect.y -= visible.y;
            }
        }
        return at;
    }
    let s = scale(native);
    let border = s.len(if native.appearance.seven {
        8
    } else if native.style & 0x0004_0000 != 0 {
        4
    } else {
        window::FRAME
    });
    let trim_left = (native.left - border).max(0);
    let trim_right = (native.right - border).max(0);
    let trim_bottom = (native.bottom - border).max(0);
    at.x += trim_left;
    at.width -= trim_left + trim_right;
    at.height -= trim_bottom;
    at.left -= trim_left;
    at.right -= trim_right;
    at.bottom -= trim_bottom;
    for b in &mut at.controls {
        b.rect.x -= trim_left;
    }
    at
}
pub fn padding(at: &Layout) -> i32 {
    if at.maximized {
        return -scale(at).at(window::FRAME);
    }
    ((at.top - scale(at).len(window::CLIENT_Y)) / 2).max(0)
}
pub fn parts(at: &Layout) -> [Rect; 4] {
    let middle = (at.height - at.top - at.bottom).max(0);
    [
        Rect::new(at.x, at.y, at.width, at.top.min(at.height)),
        Rect::new(at.x, at.y + at.top, at.left, middle),
        Rect::new(at.x + at.width - at.right, at.y + at.top, at.right, middle),
        Rect::new(at.x, at.y + at.height - at.bottom, at.width, at.bottom),
    ]
}
pub(super) fn logical_width(at: &Layout) -> i32 {
    scale(at).old_cover(at.width - 2 * content_inset(at)).max(1)
}
fn content_inset(at: &Layout) -> i32 {
    if at.maximized && at.visible.is_none() { at.left } else { 0 }
}
pub fn buttons(at: &Layout) -> Vec<ButtonLook> {
    if at.appearance.seven {
        return super::seven::buttons(at);
    }
    let s = scale(at);
    let inset = padding(at);
    at.controls
        .iter()
        .map(|b| {
            let r = window::title_button_rect(logical_width(at), b.kind);
            let x = at.width - content_inset(at) - s.len(logical_width(at) - r.x);
            let y = s.at(r.y) + inset;
            ButtonLook {
                button: b.kind,
                rect: Rect::new(x, y, s.len(r.w), s.len(r.h)),
                enabled: b.enabled,
                pressed: false,
            }
        })
        .collect()
}
pub fn hit(at: &Layout, x: i32, y: i32) -> Option<TitleButton> {
    buttons(at).iter().find(|b| b.enabled && b.rect.contains(x, y)).map(|b| b.button)
}
/// Cover the native button regions as well: hidden native buttons cannot receive clicks.
pub fn input_rect(at: &Layout) -> Rect {
    let native = at.controls.iter().map(|b| b.rect.x).min().unwrap_or(at.width);
    let custom = buttons(at).iter().map(|b| b.rect.x).min().unwrap_or(at.width);
    let x = native.min(custom).clamp(0, at.width);
    Rect::new(at.x + x, at.y, (at.width - x).max(0), at.top)
}
fn fonts(era: Era) -> Fonts<'static> {
    static F: OnceLock<[(Font, Font); 3]> = OnceLock::new();
    let faces = F.get_or_init(|| {
        Era::ALL.map(|e| {
            let t = theme::theme(e);
            (
                bevel_core::text::stored(t.font_face, t.font_px, false).unwrap(),
                bevel_core::text::stored(t.font_face, t.font_px, true).unwrap(),
            )
        })
    });
    let (regular, bold) = &faces[Era::ALL.iter().position(|e| *e == era).unwrap()];
    Fonts { regular, bold }
}
pub fn paint(at: &Layout, era: Era, pressed: Option<TitleButton>, part: usize) -> Framebuffer {
    if at.appearance.seven {
        return super::seven::paint(at, pressed, part);
    }
    let r = parts(at)[part];
    let t = theme::theme_in(era, at.appearance.depth);
    let s = scale(at);
    let mut fb = Framebuffer::new(r.w, r.h, t.colors.face);
    if r.w <= 0 || r.h <= 0 {
        return fb;
    }
    if part == 0 {
        let f = fonts(era);
        let w = logical_width(at);
        let source_buttons: Vec<_> = at
            .controls
            .iter()
            .map(|b| ButtonLook {
                button: b.kind,
                rect: window::title_button_rect(w, b.kind),
                pressed: pressed == Some(b.kind),
                enabled: b.enabled,
            })
            .collect();
        let mut source = Framebuffer::new(w, window::CLIENT_Y, t.colors.face);
        // Hearts: icon at FRAME+2, 16x16, then a two-pixel text gap.
        window::paint_frame(
            &mut source,
            t,
            &f,
            &Frame { era, title: &at.title, icon: at.icon.as_deref(), active: at.active, buttons: &source_buttons },
        );
        let mut background = Framebuffer::new(w, window::CLIENT_Y, t.colors.face);
        window::paint_frame(
            &mut background,
            t,
            &f,
            &Frame { era, title: "", icon: at.icon.as_deref(), active: at.active, buttons: &source_buttons },
        );
        let text_right = source_buttons.first().map_or(w - window::FRAME, |b| b.rect.x - 2).max(0);
        if text_right < w {
            source.blit_part(&background, Rect::new(text_right, 0, w - text_right, window::CLIENT_Y), text_right, 0);
        }
        if at.maximized
            && let Some(button) = source_buttons.iter().find(|b| b.button == TitleButton::Maximize)
        {
            let r = button.rect;
            source.fill(r.inset(2, 2, 2, 2), t.colors.face);
            let offset = i32::from(pressed == Some(TitleButton::Maximize));
            for (dx, dy) in [(5, 2), (3, 5)] {
                let b = Rect::new(r.x + dx + offset, r.y + dy + offset, 6, 6);
                source.fill(b, t.colors.face);
                source.frame(b, t.colors.text, t.colors.text);
                source.hline(b.x, b.y + 1, b.w, t.colors.text);
            }
        }
        let inset = content_inset(at);
        let width = (at.width - 2 * inset).max(1);
        let canvas = s.enlarge_part(&source, Rect::new(0, 0, width, s.len(window::CLIENT_Y)));
        let pad = padding(at);
        // Sample a clean row above the icon/buttons; extending a button row leaves
        // vertical tracks above and below the compact controls.
        let mut gradient = Framebuffer::new(w, 1, t.colors.face);
        gradient
            .pixels
            .copy_from_slice(&background.pixels[(window::FRAME * w) as usize..((window::FRAME + 1) * w) as usize]);
        let blank = s.enlarge_part(&gradient, Rect::new(0, 0, width, 1));
        for y in (if at.maximized { 0 } else { s.at(window::FRAME) })..(at.top - s.len(1)).max(0) {
            if y >= fb.height {
                break;
            }
            let dst = (y * at.width + inset) as usize;
            fb.pixels[dst..dst + width as usize].copy_from_slice(&blank.pixels[..width as usize]);
        }
        let y0 = s.at(window::FRAME);
        let y1 = s.at(window::FRAME + window::CAPTION_H).min(canvas.height);
        for y in y0..y1 {
            if y + pad >= at.top {
                break;
            }
            if y + pad < 0 {
                continue;
            }
            let src = (y * width) as usize;
            let dst = ((y + pad) * at.width + inset) as usize;
            fb.pixels[dst..dst + width as usize].copy_from_slice(&canvas.pixels[src..src + width as usize]);
        }
        // Clear the former scaled controls and draw each at a fixed sampling
        // phase. Changing the window width must not resample their glyphs.
        if let Some(first) = buttons(at).first() {
            let from = (first.rect.x - 2).max(0);
            for y in (s.at(window::FRAME) + pad).max(0)..(s.at(window::FRAME + window::CAPTION_H) + pad).min(at.top) {
                for x in from..(at.width - s.at(window::FRAME)).max(from) {
                    fb.set(x, y, blank.get((x - inset).clamp(0, width - 1), 0));
                }
            }
        }
        for b in buttons(at) {
            let local = ButtonLook { rect: Rect::new(0, 0, 16, 14), pressed: pressed == Some(b.button), ..b };
            let mut face = Framebuffer::new(16, 14, t.colors.face);
            window::paint_frame(
                &mut face,
                t,
                &f,
                &Frame { era, title: "", icon: None, active: at.active, buttons: &[local] },
            );
            if at.maximized && b.button == TitleButton::Maximize {
                face.fill(Rect::new(2, 2, 12, 10), t.colors.face);
                let offset = i32::from(local.pressed);
                for (dx, dy) in [(5, 2), (3, 5)] {
                    let r = Rect::new(dx + offset, dy + offset, 6, 6);
                    face.fill(r, t.colors.face);
                    face.frame(r, t.colors.text, t.colors.text);
                    face.hline(r.x, r.y + 1, r.w, t.colors.text);
                }
            }
            fb.blit(&s.enlarge_part(&face, Rect::new(0, 0, b.rect.w, b.rect.h)), b.rect.x, b.rect.y);
        }
    }
    if at.maximized {
        return fb;
    }
    for y in 0..r.h {
        for x in 0..r.w {
            let gx = r.x - at.x + x;
            let gy = r.y - at.y + y;
            for (d, light, dark) in
                [(0, t.colors.light, t.colors.dark_shadow), (1, t.colors.highlight, t.colors.shadow)]
            {
                let a = s.at(d);
                let b = s.at(d + 1);
                if (gx >= a && gx < b) || (gy >= a && gy < b) {
                    fb.set(x, y, light);
                    break;
                }
                if (gx >= at.width - b && gx < at.width - a) || (gy >= at.height - b && gy < at.height - a) {
                    fb.set(x, y, dark);
                    break;
                }
            }
        }
    }
    fb
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(width: i32, dpi: u32) -> Layout {
        Layout {
            x: 20,
            y: 30,
            width,
            height: 300,
            top: (38 * dpi / 120) as i32,
            left: 8,
            right: 8,
            bottom: 8,
            dpi,
            title: "A very long title deliberately extending behind the caption controls".into(),
            style: 0,
            maximized: false,
            active: true,
            icon: Some(Arc::new(Icon { width: 16, height: 16, pixels: vec![0xFFFF0000; 256] })),
            appearance: Appearance::default(),
            caption_scale: Scale::from_quarters(((38 * dpi / 120) as i32 * 4 / window::CLIENT_Y).clamp(4, 32)),
            visible: None,
            controls: [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close]
                .map(|kind| CaptionButton { kind, rect: Rect::new(width - 180, 0, 60, 38), enabled: true })
                .to_vec(),
        }
    }
    #[test]
    fn compact_controls_scale_and_do_not_depend_on_height() {
        for dpi in [96, 120, 144, 192, 240] {
            let mut at = sample(640, dpi);
            let before = buttons(&at);
            at.height += 400;
            assert_eq!(
                before.iter().map(|b| b.rect).collect::<Vec<_>>(),
                buttons(&at).iter().map(|b| b.rect).collect::<Vec<_>>()
            );
            for b in before {
                assert!((b.rect.w - scale(&at).len(16)).abs() <= 1);
                assert!((b.rect.h - scale(&at).len(14)).abs() <= 1);
            }
        }
    }
    #[test]
    fn button_pixels_are_invariant_across_every_width_phase() {
        for seven in [false, true] {
            for q in [4, 5, 6, 7, 8] {
                let mut at = sample(640, 120);
                at.caption_scale = Scale::from_quarters(q);
                at.top = if seven { at.caption_scale.len(30) } else { at.caption_scale.len(22) } + 4;
                at.appearance.seven = seven;
                let crop = |at: &Layout, b: ButtonLook| {
                    let image = paint(at, Era::Win98, None, 0);
                    let mut p = Framebuffer::new(b.rect.w, b.rect.h, 0);
                    p.blit_part(&image, b.rect, 0, 0);
                    p
                };
                let expected: Vec<_> = buttons(&at).into_iter().map(|b| (b.button, crop(&at, b))).collect();
                for width in 620..650 {
                    at.width = width;
                    at.x = 650 - width;
                    at.y = width - 600;
                    at.height = 900 - width;
                    for (kind, image) in &expected {
                        let b = buttons(&at).into_iter().find(|b| b.button == *kind).unwrap();
                        assert_eq!(*image, crop(&at, b), "seven={seven} q={q} width={width} button={kind:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn maximized_caption_starts_at_visible_top_and_keeps_entire_icon() {
        let mut native = sample(1938, 120);
        native.x = -9;
        native.y = -9;
        native.maximized = true;
        native.top = 38;
        native.visible = Some(Rect::new(9, 9, 1920, 1030));
        native.caption_scale = Scale::from_quarters(6);
        let at = presentation(&native);
        assert_eq!((at.x, at.y, at.width, at.top), (0, 0, 1920, 29));
        let image = paint(&at, Era::Win98, None, 0);
        let red = image.pixels.iter().filter(|p| **p == 0xffff0000).count();
        assert_eq!(red, 23 * 24, "one fractional x-edge is blended, all 24 icon rows must survive");
        let rows = (0..image.height).filter(|y| (0..image.width).any(|x| image.get(x, *y) == 0xffff0000)).count();
        assert_eq!(rows, 24);
        for b in buttons(&at) {
            assert!(b.rect.y >= 0 && b.rect.bottom() <= at.top);
        }
    }
    #[test]
    fn presentation_uses_classic_frame_and_preserves_native_client_edges() {
        for sizable in [false, true] {
            let mut native = sample(640, 120);
            native.left = 9;
            native.right = 9;
            native.bottom = 9;
            native.top = 38;
            native.style = if sizable { 0x0004_0000 } else { 0 };
            let at = presentation(&native);
            let s = scale(&at);
            assert_eq!(s.quarters(), 6);
            assert_eq!(at.left, s.len(if sizable { 4 } else { 3 }));
            assert_eq!(at.x + at.left, native.x + native.left);
            assert_eq!(at.x + at.width - at.right, native.x + native.width - native.right);
            assert_eq!(at.y + at.height - at.bottom, native.y + native.height - native.bottom);
            for b in buttons(&at) {
                assert_eq!((b.rect.w, b.rect.h), (24, 21));
            }
            native.maximized = true;
            assert_eq!(presentation(&native), native);
        }
    }
    #[test]
    fn extra_caption_height_has_no_button_or_icon_tracks() {
        let at = sample(640, 120);
        let image = paint(&at, Era::Win98, None, 0);
        let s = scale(&at);
        let start = s.at(window::FRAME);
        let end = s.at(window::FRAME + window::CAPTION_H) + padding(&at);
        // Rows above/below the centered classic caption are clean gradient only.
        for x in s.at(4)..at.width - s.at(4) {
            let reference = image.pixels[(start * at.width + x) as usize];
            for y in start..start + padding(&at) {
                assert_eq!(image.pixels[(y * at.width + x) as usize], reference, "upper {x},{y}");
            }
            for y in end..at.top - s.len(1) {
                assert_eq!(image.pixels[(y * at.width + x) as usize], reference, "lower {x},{y}");
            }
        }
    }
    #[test]
    fn strips_do_not_cover_client_scrollbars_and_input_covers_native_buttons() {
        let at = sample(640, 120);
        let client =
            Rect::new(at.x + at.left, at.y + at.top, at.width - at.left - at.right, at.height - at.top - at.bottom);
        for r in parts(&at) {
            assert!(!(r.x < client.right() && client.x < r.right() && r.y < client.bottom() && client.y < r.bottom()));
        }
        let input = input_rect(&at);
        for b in buttons(&at) {
            assert!(input.contains(at.x + b.rect.x, at.y + b.rect.y));
        }
        for b in &at.controls {
            assert!(input.contains(at.x + b.rect.x, at.y + b.rect.y));
        }
    }
    #[test]
    fn title_is_clipped_and_icon_has_hearts_spacing() {
        let mut at = sample(180, 96);
        let full = paint(&at, Era::Win98, None, 0);
        at.title.clear();
        let blank = paint(&at, Era::Win98, None, 0);
        let first = buttons(&at)[0].rect.x - 2;
        for y in 0..at.top {
            for x in first..at.width {
                let i = (y * at.width + x) as usize;
                assert_eq!(full.pixels[i], blank.pixels[i]);
            }
        }
        let s = scale(&at);
        let i = ((s.at(5) + padding(&at)) * at.width + s.at(6)) as usize;
        assert_eq!(full.pixels[i], 0xFFFF0000);
        for y in s.at(4) + padding(&at)..s.at(20) + padding(&at) {
            // Only wholly covered gap pixels; fractional area scaling mixes the
            // first text column into the pixel straddling the right gap edge.
            for x in s.len(21)..(23 * s.quarters() / 4) {
                let i = (y * at.width + x) as usize;
                assert_eq!(full.pixels[i], blank.pixels[i]);
            }
        }
    }
    #[test]
    fn pressed_changes_only_its_compact_button_and_hit_matches() {
        let at = sample(640, 120);
        let plain = paint(&at, Era::Win98, None, 0);
        for b in buttons(&at) {
            assert_eq!(hit(&at, b.rect.x + b.rect.w / 2, b.rect.y + b.rect.h / 2), Some(b.button));
            let down = paint(&at, Era::Win98, Some(b.button), 0);
            assert_ne!(plain.pixels, down.pixels);
            for y in 0..at.top {
                for x in 0..at.width {
                    if !b.rect.inset(-1, -1, -1, -1).contains(x, y) {
                        let i = (y * at.width + x) as usize;
                        assert_eq!(plain.pixels[i], down.pixels[i]);
                    }
                }
            }
        }
    }
    #[test]
    fn tiny_and_maximized_frames_keep_buttons_inside_visible_bounds() {
        for width in [30, 80, 120, 160, 640, 1920] {
            for dpi in [96, 120, 144, 192] {
                let mut at = sample(width, dpi);
                for maximized in [false, true] {
                    at.maximized = maximized;
                    for part in 0..4 {
                        let image = paint(&at, Era::Win98, None, part);
                        assert_eq!(image.pixels.len(), (image.width * image.height) as usize);
                    }
                    if width >= 160 {
                        for b in buttons(&at) {
                            assert!(b.rect.x >= 0 && b.rect.right() <= width - content_inset(&at));
                            assert!(b.rect.y >= 0 && b.rect.bottom() <= at.top);
                        }
                    }
                }
            }
        }
    }
}
