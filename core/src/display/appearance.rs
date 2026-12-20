//! Display Properties > Appearance. All edits live in the sheet up to Apply or OK.
//! The sample uses Bevel95's normal frame, button and taskbar painters.
use super::form::{DisplayProperties, Part, focus_dots};
use super::settings;
use crate::appearance::{Palette, Role, Role::*, schemes};
use crate::dialog;
use crate::fb::{Framebuffer, Rect};
use crate::kit::Key;
use crate::paint::{self, Bar, Task, TaskState};
use crate::text::{Font, Fonts};
use crate::theme::{Era, Theme, theme_in};
use crate::window::{self, ButtonLook, Frame, TitleButton};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Scheme,
    Item,
}
use Field::*;

const PREVIEW: Rect = Rect::new(23, 63, 358, 230);
const RESET: Rect = Rect::new(289, 321, 92, 23);
const ROW: i32 = 13;
const SWATCHES: [(Rect, &str); 3] = [
    (Rect::new(213, 368, 49, 23), "&Color:"),
    (Rect::new(272, 368, 49, 23), "Color &2:"),
    (Rect::new(331, 368, 50, 23), "&Text:"),
];

/// Each item has a colour, title bars can have a gradient and some items have text.
const ITEMS: &[(&str, Role, Option<Role>, Option<Role>)] = &[
    ("3D Objects (Taskbar)", Face, None, Some(Text)),
    ("Active Title Bar", Active, Some(ActiveEnd), Some(ActiveText)),
    ("Desktop", Desktop, None, None),
    ("Inactive Title Bar", Inactive, Some(InactiveEnd), Some(InactiveText)),
    ("Menu", Menu, None, Some(MenuText)),
    ("Selected Items", Selection, None, Some(SelectionText)),
    ("ToolTip", Tip, None, Some(TipText)),
    ("Window", Window, None, Some(WindowText)),
    ("3D Highlight", Highlight, None, None),
    ("3D Light", Light, None, None),
    ("3D Shadow", Shadow, None, None),
    ("3D Dark Shadow", DarkShadow, None, None),
];

impl Field {
    fn rect(self) -> Rect {
        match self {
            Scheme => Rect::new(23, 322, 254, 21),
            Item => Rect::new(23, 369, 179, 21),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Appearance {
    pub shown: Palette,
    pub applied: Palette,
    pub(crate) open: Option<(Field, usize)>,
    schemes: Vec<(&'static str, Palette)>,
    item: usize,
    era: Era,
}

impl Appearance {
    pub fn new(era: Era, saved: Option<Palette>) -> Self {
        let shown = saved.unwrap_or_else(|| Palette::standard(era));
        Self { shown, applied: shown, open: None, schemes: schemes(era), item: 0, era }
    }

    pub fn role(&self, i: usize) -> Option<Role> {
        let (_, color, end, text) = ITEMS[self.item];
        match i {
            0 => Some(color),
            1 if self.era != Era::Win95 => end,
            2 => text,
            _ => None,
        }
    }

    fn count(&self, field: Field) -> usize {
        match field {
            Scheme => self.schemes.len(),
            Item => ITEMS.len(),
        }
    }

    fn name(&self, field: Field, i: usize) -> &'static str {
        match field {
            Scheme => self.schemes.get(i).map_or("(Custom)", |s| s.0),
            Item => ITEMS[i].0,
        }
    }

    fn selected(&self, field: Field) -> usize {
        match field {
            Scheme => self.schemes.iter().position(|s| s.1 == self.shown).unwrap_or(self.schemes.len()),
            Item => self.item,
        }
    }

    pub(super) fn choose(&mut self, field: Field, i: usize) {
        if i >= self.count(field) {
            return;
        }
        match field {
            Scheme => self.shown = self.schemes[i].1,
            Item => self.item = i,
        }
    }

    pub(super) fn toggle(&mut self, field: Field) {
        if self.open.is_some() {
            self.close(true);
        } else {
            self.open = Some((field, self.selected(field) % self.count(field)));
        }
    }

    pub(super) fn close(&mut self, take: bool) {
        if let Some((field, at)) = self.open.take()
            && take
        {
            self.choose(field, at);
        }
    }

    pub(super) fn key(&mut self, field: Field, key: Key) -> bool {
        let at = self.open.map_or_else(|| self.selected(field), |(_, i)| i);
        let last = self.count(field) - 1;
        let to = match key {
            Key::F4 | Key::Space => {
                self.toggle(field);
                return true;
            }
            Key::Home => 0,
            Key::End => last,
            Key::Up | Key::Left => at.saturating_sub(1),
            Key::Down | Key::Right => {
                if at > last {
                    0
                } else {
                    (at + 1).min(last)
                }
            }
            _ => return false,
        };
        self.point(field, to);
        true
    }

    pub(super) fn typed(&mut self, field: Field, ch: char) {
        let n = self.count(field);
        let at = self.open.map_or_else(|| self.selected(field) % n, |(_, i)| i);
        if let Some(i) = (1..=n)
            .map(|k| (at + k) % n)
            .find(|&i| self.name(field, i).starts_with(|c: char| c.eq_ignore_ascii_case(&ch)))
        {
            self.point(field, i);
        }
    }

    fn point(&mut self, field: Field, i: usize) {
        if self.open.is_some() {
            self.open = Some((field, i));
        } else {
            self.choose(field, i);
        }
    }

    // Both lists open upwards into the sample, keeping every scheme visible even at 1x.
    fn drop_rect(&self, field: Field) -> Rect {
        let r = field.rect();
        let h = self.count(field) as i32 * ROW + 2;
        Rect::new(r.x, r.y - h, r.w, h)
    }

    pub(super) fn parts(&self, parts: &mut Vec<(Part, Rect)>) {
        if let Some((field, _)) = self.open {
            let r = self.drop_rect(field);
            for i in 0..self.count(field) {
                parts.push((Part::AppearanceRow(i), Rect::new(r.x + 1, r.y + 1 + ROW * i as i32, r.w - 2, ROW)));
            }
        }
        parts.extend([
            (Part::Field(Scheme), Scheme.rect()),
            (Part::Field(Item), Item.rect()),
            (Part::ResetScheme, RESET),
        ]);
        for (i, &(r, _)) in SWATCHES.iter().enumerate() {
            parts.push((Part::Swatch(i), r));
        }
        for (role, r) in sample_areas() {
            parts.push((Part::Sample(role), r));
        }
    }

    pub(super) fn select_sample(&mut self, role: Role) {
        if let Some(i) = ITEMS.iter().position(|item| item.1 == role) {
            self.item = i;
        }
    }
}

// Front to back. The title and body of each window select different items.
const BACK: Rect = Rect::new(36, 76, 293, 134);
const FRONT: Rect = Rect::new(55, 101, 303, 138);
const MESSAGE: Rect = Rect::new(147, 163, 190, 87);
const TIP: Rect = Rect::new(69, 210, 56, 19);
const SELECTED: Rect = Rect::new(101, 124, 58, 17);
const MENU: Rect = Rect::new(58, 124, 297, 17);
const CLIENT: Rect = Rect::new(60, 143, 293, 91);

fn title(r: Rect) -> Rect {
    Rect::new(r.x + 3, r.y + 3, r.w - 6, 18)
}

fn sample_areas() -> [(Role, Rect); 12] {
    [
        (Active, title(MESSAGE)),
        (Face, MESSAGE),
        (Tip, TIP),
        (Selection, SELECTED),
        (Menu, MENU),
        (Window, CLIENT),
        (Active, title(FRONT)),
        (Face, FRONT),
        (Inactive, title(BACK)),
        (Face, BACK),
        (Face, Rect::new(25, 263, 354, 28)),
        (Desktop, PREVIEW),
    ]
}

fn sample(fb: &mut Framebuffer, t: &Theme, fonts: &Fonts) {
    let c = &t.colors;
    let font = fonts.regular;
    let frame = |r: Rect, label: &str, active: bool| {
        let mut image = Framebuffer::new(r.w, r.h, c.face);
        let button = TitleButton::Close;
        let close = ButtonLook { button, rect: window::title_button_rect(r.w, button), pressed: false, enabled: true };
        window::paint_frame(
            &mut image,
            t,
            fonts,
            &Frame { era: t.era, title: label, icon: None, active, buttons: &[close] },
        );
        image
    };
    fb.blit(&frame(BACK, "Inactive Window", false), BACK.x, BACK.y);
    fb.blit(&frame(FRONT, "Active Window", true), FRONT.x, FRONT.y);
    fb.fill(MENU, c.menu);
    font.draw(fb, 65, 126, "Normal", c.menu_text);
    fb.fill(SELECTED, c.menu_highlight);
    font.draw(fb, 108, 126, "Selected", c.menu_highlight_text);
    font.draw(fb, 168, 126, "Disabled", c.shadow);
    dialog::well(fb, CLIENT, c);
    font.draw(fb, 68, 150, "Window Text", c.window_text);
    fb.fill(TIP, c.tip_face);
    fb.frame(TIP, c.tip_border, c.tip_border);
    font.draw(fb, 76, 213, "ToolTip", c.tip_text);
    fb.blit(&frame(MESSAGE, "Message Box", true), MESSAGE.x, MESSAGE.y);
    font.draw(fb, 161, 195, "Message Text", c.text);
    dialog::push_button(fb, t, font, Rect::new(205, 218, 75, 23), "OK", true, false, false, true, true);
    let mut bar = Framebuffer::new(PREVIEW.w - 4, t.bar.height, c.face);
    let task = |title: &str, state| Task { title: title.into(), icon: None, state };
    paint::paint_bar(
        &mut bar,
        t,
        fonts,
        &Bar {
            tasks: vec![task("Inactive Window", TaskState::Normal), task("Active Window", TaskState::Active)],
            clock: "12:00 PM".into(),
            clock_widest: "12:00 PM".into(),
            ..Bar::default()
        },
    );
    fb.blit(&bar, PREVIEW.x + 2, PREVIEW.bottom() - 2 - bar.height);
}

pub(super) fn paint(fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, font: &Font, p: &DisplayProperties) {
    let a = &p.appearance;
    let c = &theme.colors;
    let preview = a.shown.theme(theme_in(p.era, p.colors));
    let inside = dialog::well(fb, PREVIEW, c);
    fb.fill(inside, preview.colors.desktop);
    sample(fb, &preview, fonts);
    let label = |fb: &mut Framebuffer, r: Rect, text: &str, enabled: bool| {
        font.draw_label(fb, (r.x, r.y - 16), text, i32::MAX, if enabled { c.text } else { c.shadow }, p.show_keys);
    };
    let button = |fb: &mut Framebuffer, part, r, name| {
        dialog::push_button(
            fb,
            theme,
            font,
            r,
            name,
            p.default_button() == part,
            p.pressed == Some(part),
            p.focus == part && p.show_keys,
            p.enabled(part),
            p.show_keys,
        );
    };
    for (field, caption) in [(Scheme, "&Scheme:"), (Item, "&Item:")] {
        let r = field.rect();
        label(fb, r, caption, true);
        let name = a.name(field, a.selected(field));
        settings::paint_field(
            fb,
            theme,
            font,
            r,
            name,
            p.focus == Part::Field(field) && a.open.is_none(),
            a.open.is_some_and(|(f, _)| f == field),
            p.show_keys,
        );
    }
    button(fb, Part::ResetScheme, RESET, "&Default");
    for (i, &(r, name)) in SWATCHES.iter().enumerate() {
        let part = Part::Swatch(i);
        label(fb, r, name, p.enabled(part));
        button(fb, part, r, "");
        if let Some(role) = a.role(i) {
            let offset = i32::from(p.pressed == Some(part));
            let chip = Rect::new(r.x + 6 + offset, r.y + 6 + offset, r.w - 22, 11);
            fb.fill(chip, a.shown.get(role));
            fb.frame(chip, c.dark_shadow, c.highlight);
            for j in 0..4 {
                fb.hline(r.right() - 13 + j + offset, r.y + 10 + j + offset, 7 - 2 * j, c.text);
            }
        }
    }
    if let Some((field, hover)) = a.open {
        let r = a.drop_rect(field);
        fb.fill(r, c.window);
        fb.frame(r, c.window_text, c.window_text);
        for i in 0..a.count(field) {
            let row = Rect::new(r.x + 1, r.y + 1 + ROW * i as i32, r.w - 2, ROW);
            let ink = if i == hover {
                fb.fill(row, c.menu_highlight);
                c.menu_highlight_text
            } else {
                c.window_text
            };
            font.draw(fb, row.x + 2, row.y, a.name(field, i), ink);
            if i == hover {
                focus_dots(fb, theme, row, (row.x, row.y));
            }
        }
    }
}
