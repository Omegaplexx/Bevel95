//! Windows 7 Basic, reusing Bevel95's shared frame and Explorer caption controls.
use super::render::{self, Layout};
use bevel_core::{
    aero_controls::{self, Glass},
    fb::{Framebuffer, Rect},
    window::{ButtonLook, TitleButton},
};
use std::{cell::RefCell, rc::Rc};
struct FrameTemplate {
    logical: Framebuffer,
    pixels: Framebuffer,
}
thread_local! {
    static FRAMES:RefCell<Vec<(bool,bevel_core::scale::Scale,Rc<FrameTemplate>)>>=const {RefCell::new(Vec::new())};
}
fn frame_template(at: &Layout) -> Rc<FrameTemplate> {
    let scale = render::scale(at);
    FRAMES.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, _, image)) = cache.iter().find(|(active, s, _)| *active == at.active && *s == scale) {
            return image.clone();
        }
        let g = glass(at, 128, 160);
        let mut source = Framebuffer::new(128, 160, 0xffb9d1ea);
        aero_controls::frame_plain(&mut source, &g, "");
        let image = Rc::new(FrameTemplate { pixels: scale.enlarge(&source), logical: source });
        cache.push((at.active, scale, image.clone()));
        if cache.len() > 8 {
            cache.remove(0);
        }
        image
    })
}
fn plan(at: &Layout) -> (i32, i32) {
    let s = render::scale(at);
    (s.old_cover(at.width).max(112), if at.maximized { 8 } else { 0 })
}
fn title_width(at: &Layout, source_width: i32, scale: bevel_core::scale::Scale) -> i32 {
    buttons(at)
        .first()
        // `CaptionButton::rect` is already local to the native window.
        .map(|button| scale.old_fit(button.rect.x))
        .unwrap_or(source_width - 10)
        .min(source_width)
}
pub fn buttons(at: &Layout) -> Vec<ButtonLook> {
    let s = render::scale(at);
    let source_width = s.old_cover(at.width);
    let controls = bevel_core::folder::seven::caption_controls(source_width, at.maximized, true);
    let button_width = s.len(31);
    let button_height = s.len(17);
    let gap = s.len(2);
    let right_inset = source_width - controls[2].1.right();
    let first_x = at.width - s.len(right_inset) - 3 * button_width - 2 * gap;
    controls
        .into_iter()
        .enumerate()
        .filter_map(|(index, (kind, logical))| {
            let native = at.controls.iter().find(|button| button.kind == kind)?;
            Some(ButtonLook {
                button: kind,
                rect: Rect::new(first_x + index as i32 * (button_width + gap), s.at(logical.y), button_width, button_height),
                enabled: native.enabled,
                pressed: false,
            })
        })
        .collect()
}
fn glass(at: &Layout, w: i32, h: i32) -> Glass {
    Glass {
        glass: Framebuffer::new(w, h, if at.active { 0xffb9d1ea } else { 0xffd7e4f2 }),
        at: (0, 0),
        screen: (w, h),
        basic: true,
        active: at.active,
        vista: false,
    }
}
fn paint_control(at: &Layout, b: ButtonLook, down: bool) -> Framebuffer {
    let mut fb = Framebuffer::new(31, 17, if at.active { 0xffb9d1ea } else { 0xffd7e4f2 });
    let glass = glass(at, 31, 17);
    let mut cursor = windows_sys::Win32::Foundation::POINT::default();
    let hot = down
        || (unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut cursor) } != 0
            && b.rect.contains(cursor.x - at.x, cursor.y - at.y));
    // Use the same caption parts as Bevel95's Windows 7 Explorer windows,
    // including Basic's real maximize/restore glyph and red close control.
    bevel_core::luna_controls::with_hot(hot.then_some((15, 8)), || {
        bevel_core::folder::seven::paint_caption_control(
            &mut fb,
            &glass,
            Rect::new(0, 0, 31, 17),
            b.button,
            down,
            hot,
            at.maximized,
            b.enabled,
        );
    });
    render::scale(at).enlarge_part(&fb, Rect::new(0, 0, b.rect.w, b.rect.h))
}
pub fn paint(at: &Layout, pressed: Option<TitleButton>, part: usize) -> Framebuffer {
    let r = render::parts(at)[part];
    let s = render::scale(at);
    let mut out = Framebuffer::new(r.w, r.h, if at.active { 0xffb9d1ea } else { 0xffd7e4f2 });
    if r.w <= 0 || r.h <= 0 {
        return out;
    }
    if part == 0 {
        let (w, delta) = plan(at);
        let mut source = Framebuffer::new(w, 48, 0xffb9d1ea);
        // Native button coordinates are screen pixels relative to this window;
        // caption text is laid out in the source (1x) framebuffer. Convert the
        // control edge before eliding, otherwise a nonzero window x can erase
        // the entire title (and DPI scaling can run it under the buttons).
        let title_right = title_width(at, w, s);
        let title = bevel_core::text::segoe_caption().elide(&at.title, (title_right - 34).max(0));
        let template = frame_template(at);
        // The same nine-slice as the shared Basic frame, reusing decoded art.
        // Keep an opaque background under ClearType instead of drawing text
        // onto transparent black, which would introduce dark glyph halos.
        for y in 0..source.height {
            let row = &mut source.pixels[(y * w) as usize..((y + 1) * w) as usize];
            row.fill(template.logical.get(50, y));
            let left = 28.min(w);
            let right = 35.min(w - left);
            let from = (y * 128) as usize;
            row[..left as usize].copy_from_slice(&template.logical.pixels[from..from + left as usize]);
            row[(w - right) as usize..]
                .copy_from_slice(&template.logical.pixels[from + (128 - right) as usize..from + 128]);
        }
        if at.maximized {
            for y in 0..aero_controls::TOP {
                let t = y * 256 / 30;
                let channel = |a: i32, b: i32| ((a * (256 - t) + b * t) / 256) as u32;
                source.hline(
                    0,
                    y,
                    w,
                    0xff000000 | channel(0x98, 0xb9) << 16 | channel(0xb4, 0xd1) << 8 | channel(0xd0, 0xea),
                );
            }
        }
        let icon_y = 10 - delta;
        if let Some(icon) = &at.icon {
            source.draw_icon(icon, 10, icon_y);
        }
        bevel_core::text::segoe_caption().draw(
            &mut source,
            30,
            11 - delta,
            &title,
            if at.active { 0xff000000 } else { 0xff434e54 },
        );
        let scaled = s.enlarge_part(&source, Rect::new(0, 0, at.width, at.top));
        out.blit(&scaled, 0, 0);
        for b in buttons(at) {
            let face = paint_control(at, b, pressed == Some(b.button));
            out.blit(&face, b.rect.x, b.rect.y);
        }
    } else {
        // Paint a small shared Basic frame and stretch only its long middle;
        // never allocate an image over the application's client.
        let cached = frame_template(at);
        let template = &cached.pixels;
        for y in 0..r.h {
            for x in 0..r.w {
                let sx = if part == 2 {
                    (template.width - r.w + x).max(0)
                } else if part == 3 {
                    if x < s.len(8) {
                        x
                    } else if x >= r.w - s.len(8) {
                        template.width - (r.w - x)
                    } else {
                        s.len(30)
                    }
                } else {
                    x
                };
                let sy = if part == 3 { (template.height - r.h + y).max(0) } else { s.len(60) };
                out.set(x, y, template.get(sx.min(template.width - 1), sy.min(template.height - 1)));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::render::CaptionButton;
    #[test]
    fn title_room_does_not_depend_on_the_windows_screen_position() {
        let mut at = Layout {
            x: 35,
            y: 70,
            width: 900,
            height: 600,
            top: 38,
            left: 8,
            right: 8,
            bottom: 8,
            dpi: 120,
            title: "Notepad title".into(),
            style: 0,
            maximized: false,
            active: true,
            controls: [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close]
                .map(|kind| CaptionButton { kind, rect: Rect::new(700, 70, 50, 38), enabled: true })
                .to_vec(),
            icon: None,
            appearance: super::render::Appearance { seven: true, ..Default::default() },
            caption_scale: bevel_core::scale::Scale::from_quarters(6),
            visible: None,
        };
        let scale = render::scale(&at);
        let first = title_width(&at, 900, scale);
        at.x = -420;
        assert_eq!(first, title_width(&at, 900, scale));
        assert_eq!(first, scale.old_fit(buttons(&at)[0].rect.x));
    }

    #[test]
    fn windows_7_basic_caption_draws_the_window_title() {
        let mut at = Layout {
            x: 320,
            y: 180,
            width: 900,
            height: 600,
            top: 38,
            left: 8,
            right: 8,
            bottom: 8,
            dpi: 120,
            title: "Untitled - Notepad".into(),
            style: 0,
            maximized: false,
            active: true,
            controls: [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close]
                .map(|kind| CaptionButton { kind, rect: Rect::new(700, 0, 60, 38), enabled: true })
                .to_vec(),
            icon: None,
            appearance: super::render::Appearance { seven: true, ..Default::default() },
            caption_scale: bevel_core::scale::Scale::from_quarters(5),
            visible: None,
        };
        let titled = paint(&at, None, 0);
        at.title.clear();
        let blank = paint(&at, None, 0);
        let title_left = render::scale(&at).at(30);
        let title_right = render::scale(&at).at(300);
        let changed = (0..at.top)
            .flat_map(|y| (title_left..title_right).map(move |x| (x, y)))
            .filter(|&(x, y)| titled.get(x, y) != blank.get(x, y))
            .count();
        assert!(changed > 20, "the visible caption title must be painted, found {changed} differing pixels");
    }

    #[test]
    fn windows_7_basic_buttons_use_bevel95_compact_spacing() {
        let mut at = Layout {
            x: 120,
            y: 80,
            width: 900,
            height: 600,
            top: 38,
            left: 8,
            right: 8,
            bottom: 8,
            dpi: 120,
            title: String::new(),
            style: 0,
            maximized: false,
            active: true,
            controls: [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close]
                .map(|kind| CaptionButton { kind, rect: Rect::new(700, 0, 60, 38), enabled: true })
                .to_vec(),
            icon: None,
            appearance: super::render::Appearance { seven: true, ..Default::default() },
            caption_scale: bevel_core::scale::Scale::from_quarters(4),
            visible: None,
        };
        let check = |at: &Layout, expected_gap: i32| {
            let buttons = buttons(at);
            assert_eq!(buttons.len(), 3);
            assert_eq!(buttons[1].rect.x - buttons[0].rect.right(), expected_gap);
            assert_eq!(buttons[2].rect.x - buttons[1].rect.right(), expected_gap);
        };
        for q in [4, 5, 6, 7, 8] {
            at.caption_scale = bevel_core::scale::Scale::from_quarters(q);
            let gap = at.caption_scale.len(2);
            check(&at, gap);
            at.maximized = true;
            check(&at, gap);
            at.maximized = false;
        }
    }
}
