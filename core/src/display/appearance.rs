//! Display Properties > Appearance. All edits live in the sheet up to Apply or OK.
//! Geometry at 96 dpi from GUIdebook's Appearance captures (docs/theme-spec.md).
use super::form::{Bar, DisplayProperties, Part, focus_dots};
use super::settings;
use crate::appearance::{Palette, Role, Role::*, schemes};
use crate::dialog;
use crate::fb::{Framebuffer, Rect};
use crate::kit::Key;
use crate::scroll::ScrollBar;
use crate::text::{Font, Fonts};
use crate::theme::{Era, Theme, theme_in};
use crate::window::{self, ButtonLook, Frame, TitleButton};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Scheme,
    Item,
}
use Field::*;

const PREVIEW: Rect = Rect::new(25, 60, 355, 193);
const SAVE: Rect = Rect::new(226, 279, 75, 23);
const DELETE: Rect = Rect::new(306, 279, 75, 23);
const ROW: i32 = 13;
const VISIBLE: usize = 16;
const SWATCHES: [Rect; 3] = [
    Rect::new(289, 326, 42, 21),
    Rect::new(337, 326, 42, 21),
    Rect::new(289, 373, 42, 21),
];

/// Each item has a colour, title bars can have a gradient and some items have text.
const ITEMS: &[(&str, Role, Option<Role>, Option<Role>)] = &[
    ("3D Objects", Face, None, Some(Text)),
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
            Scheme => Rect::new(24, 279, 197, 21),
            Item => Rect::new(24, 326, 197, 21),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Appearance {
    pub shown: Palette,
    pub applied: Palette,
    pub(crate) open: Option<(Field, usize)>,
    schemes: Vec<(String, Palette)>,
    builtins: usize,
    saved: Vec<(String, Palette)>,
    selected_scheme: Option<usize>,
    pub(super) top: usize,
    pub(super) popup: Option<(usize, usize)>,
    item: usize,
    era: Era,
}

impl Appearance {
    pub fn new(era: Era, saved: Option<Palette>) -> Self {
        let shown = saved.unwrap_or_else(|| Palette::standard(era));
        let entries: Vec<_> = schemes(era).into_iter().map(|(n, p)| (n.to_owned(), p)).collect();
        Self {
            shown, applied: shown, open: None, builtins: entries.len(), schemes: entries,
            saved: Vec::new(), selected_scheme: None, top: 0, popup: None, item: 2, era,
        }
    }

    pub fn changed(&self) -> bool {
        self.shown != self.applied || self.schemes[self.builtins..] != self.saved
    }

    pub fn mark_applied(&mut self) {
        self.applied = self.shown;
        self.saved = self.schemes[self.builtins..].to_vec();
    }

    pub fn load_schemes(&mut self, text: &str) {
        let key = crate::appearance::schemes_key(self.era);
        let line = text.lines().rev().find_map(|s| {
            let (k, v) = s.split('#').next()?.split_once('=')?;
            k.trim().eq_ignore_ascii_case(key).then(|| v.trim())
        });
        for entry in line.unwrap_or_default().split('|') {
            if let Some((name, colors)) = entry.split_once(':')
                && let Some(p) = Palette::parse(colors)
                && self.can_save(name)
            {
                self.schemes.push((name.to_owned(), p));
            }
        }
        self.mark_applied();
    }

    /// Only replace the list when edited. Leave unrelated settings alone.
    pub fn edited_schemes(&self) -> Option<String> {
        let custom = &self.schemes[self.builtins..];
        (custom != self.saved).then(|| {
            custom.iter().map(|(name, p)| format!("{name}:{}", p.setting())).collect::<Vec<_>>().join("|")
        })
    }

    pub fn can_save(&self, name: &str) -> bool {
        !name.trim().is_empty() && name.chars().count() <= 64
            && !name.contains(['#', ':', '|']) && !name.contains(char::is_control)
            && !self.schemes.iter().any(|s| s.0.eq_ignore_ascii_case(name.trim()))
    }

    pub(super) fn save_as(&mut self, name: &str) {
        if self.can_save(name) {
            self.selected_scheme = Some(self.schemes.len());
            self.schemes.push((name.trim().to_owned(), self.shown));
        }
    }

    pub fn deletable(&self) -> Option<&str> {
        let at = self.selected(Scheme);
        self.schemes.get(at).filter(|_| at >= self.builtins).map(|s| s.0.as_str())
    }

    pub(super) fn delete(&mut self) {
        if self.deletable().is_some() {
            self.schemes.remove(self.selected(Scheme));
            self.selected_scheme = None;
        }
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

    fn name(&self, field: Field, i: usize) -> &str {
        match field {
            Scheme => self.schemes.get(i).map_or("", |s| &s.0),
            Item => ITEMS[i].0,
        }
    }

    fn selected(&self, field: Field) -> usize {
        match field {
            Scheme => self.selected_scheme.filter(|&i| self.schemes.get(i).is_some_and(|s| s.1 == self.shown))
                .or_else(|| self.schemes.iter().rposition(|s| s.1 == self.shown)).unwrap_or(self.schemes.len()),
            Item => self.item,
        }
    }

    pub(super) fn choose(&mut self, field: Field, i: usize) {
        if i >= self.count(field) {
            return;
        }
        match field {
            Scheme => {
                self.shown = self.schemes[i].1;
                self.selected_scheme = Some(i);
            }
            Item => self.item = i,
        }
    }

    pub(super) fn toggle(&mut self, field: Field) {
        if self.open.is_some() {
            self.close(true);
        } else {
            let at = self.selected(field) % self.count(field);
            self.top = at.saturating_sub(VISIBLE - 1);
            self.open = Some((field, at));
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
            Key::PageUp => at.saturating_sub(VISIBLE),
            Key::PageDown => (at + VISIBLE).min(last),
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
            self.top = self.top.clamp(i.saturating_sub(VISIBLE - 1), i);
            self.open = Some((field, i));
        } else {
            self.choose(field, i);
        }
    }

    fn drop_rect(&self, field: Field) -> Rect {
        let r = field.rect();
        let h = self.count(field).min(VISIBLE) as i32 * ROW + 2;
        Rect::new(r.x, r.y - h, r.w, h)
    }

    pub(super) fn scroll(&self, field: Field) -> Option<ScrollBar> {
        let r = self.drop_rect(field);
        (self.count(field) > VISIBLE).then_some(ScrollBar {
            bar: Rect::new(r.right() - 17, r.y + 1, 16, r.h - 2),
            total: self.count(field), page: VISIBLE,
        })
    }

    fn rows(&self, field: Field) -> impl Iterator<Item = (usize, Rect)> {
        let r = self.drop_rect(field);
        let width = r.w - 2 - if self.scroll(field).is_some() { 16 } else { 0 };
        (self.top..self.count(field)).take(VISIBLE).enumerate().map(move |(n, i)| {
            (i, Rect::new(r.x + 1, r.y + 1 + ROW * n as i32, width, ROW))
        })
    }

    pub(super) fn parts(&self, parts: &mut Vec<(Part, Rect)>) {
        if let Some((index, _)) = self.popup {
            for i in 0..=OTHER {
                parts.push((Part::Chip(i), chip(index, i)));
            }
        }
        if let Some((field, _)) = self.open {
            if let Some(bar) = self.scroll(field) {
                let r = bar.rects(self.top);
                for (what, rect) in [(Bar::Up, r.up), (Bar::Down, r.down), (Bar::PageUp, r.page_up),
                    (Bar::PageDown, r.page_down), (Bar::Thumb, r.thumb)] {
                    parts.push((Part::SchemeScroll(what), rect));
                }
            }
            for (i, row) in self.rows(field) {
                parts.push((Part::AppearanceRow(i), row));
            }
        }
        parts.extend([
            (Part::Field(Scheme), Scheme.rect()),
            (Part::Field(Item), Item.rect()),
            (Part::SaveScheme, SAVE),
            (Part::DeleteScheme, DELETE),
        ]);
        for (i, &r) in SWATCHES.iter().enumerate() {
            if i != 1 || self.era != Era::Win95 {
                parts.push((Part::Swatch(i), r));
            }
        }
        for (role, r) in sample_areas(self.era) {
            parts.push((Part::Sample(role), r));
        }
    }

    pub(super) fn select_sample(&mut self, role: Role) {
        if let Some(i) = ITEMS.iter().position(|item| item.1 == role) {
            self.item = i;
        }
    }
}

// The original sample has two sizable windows and a fixed dialog in front.
const BACK: Rect = Rect::new(35, 70, 316, 151);
const FRONT: Rect = Rect::new(39, 93, 335, 133);
const MESSAGE: Rect = Rect::new(47, 178, 213, 69);
const MENU: Rect = Rect::new(43, 115, 327, 19);
const CLIENT: Rect = Rect::new(43, 134, 327, 88);

fn title(r: Rect) -> Rect {
    let inset = if r == MESSAGE { 3 } else { 4 };
    Rect::new(r.x + inset, r.y + inset, r.w - inset * 2, 18)
}

fn selected(era: Era) -> Rect {
    if era == Era::Win2000 { Rect::new(140, 115, 53, 19) } else { Rect::new(141, 115, 54, 19) }
}

fn sample_areas(era: Era) -> [(Role, Rect); 10] {
    [
        (Active, title(MESSAGE)), (Face, MESSAGE), (Selection, selected(era)),
        (Menu, MENU), (Window, CLIENT), (Active, title(FRONT)), (Face, FRONT),
        (Inactive, title(BACK)), (Face, BACK), (Desktop, PREVIEW),
    ]
}

fn sample(fb: &mut Framebuffer, t: &Theme, fonts: &Fonts) {
    let c = &t.colors;
    let font = fonts.regular;
    let frame = |r: Rect, label: &str, active: bool| {
        let mut image = Framebuffer::new(r.w, r.h, c.face);
        let buttons = [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close].map(|button| {
            let mut rect = window::title_button_rect(r.w, button);
            if r != MESSAGE {
                if r == FRONT { rect.x -= 1; }
                rect.y += 1;
            }
            ButtonLook { button, rect, pressed: false, enabled: true }
        });
        let buttons = if r == MESSAGE { &buttons[2..] } else { &buttons[..] };
        let f = Frame { era: t.era, title: label, icon: None, active, buttons };
        if r == MESSAGE {
            window::paint_frame(&mut image, t, fonts, &f);
        } else {
            window::paint_frame_inset(&mut image, t, fonts, &f, 4);
        }
        image
    };
    fb.blit(&frame(BACK, "Inactive Window", false), BACK.x, BACK.y);
    fb.blit(&frame(FRONT, "Active Window", true), FRONT.x, FRONT.y);
    fb.fill(MENU, c.menu);
    font.draw(fb, 49, 117, "Normal", c.menu_text);
    let sel = selected(t.era);
    let dx = if t.era == Era::Win2000 { 94 } else { 95 };
    font.draw(fb, dx + 1, 118, "Disabled", c.highlight);
    font.draw(fb, dx, 117, "Disabled", c.shadow);
    if t.era == Era::Win95 {
        fb.fill(sel.inset(0, 1, 0, 1), c.menu_highlight);
        font.draw(fb, 147, 117, "Selected", c.menu_highlight_text);
    } else {
        fb.frame(sel, c.shadow, c.highlight);
        font.draw(fb, sel.x + 7, 118, "Selected", c.menu_text);
    }
    dialog::well(fb, CLIENT, c);
    // 9x shows the sample window text and OK in the larger bold face.
    static BIG: std::sync::LazyLock<Font> = std::sync::LazyLock::new(|| {
        crate::text::stored("MS Sans Serif", 13, true).expect("the stored MS Sans Serif letters")
    });
    let (window_font, ok_font) = if t.era == Era::Win2000 { (fonts.bold, font) } else { (&*BIG, &*BIG) };
    window_font.draw(fb, 47, 138, "Window Text", c.window_text);
    for y in 152..204 {
        for x in 352..368 {
            fb.set(x, y, if t.era == Era::Win2000 { c.face } else if (x + y) % 2 == 0 { c.highlight } else { c.face });
        }
    }
    for (y, up) in [(136, true), (204, false)] {
        crate::properties::scroll_arrow(fb, c, Rect::new(352, y, 16, 16), up, false);
    }
    fb.blit(&frame(MESSAGE, "Message Box", true), MESSAGE.x, MESSAGE.y);
    font.draw(fb, 53, 202, "Message Text", c.text);
    dialog::push_button(fb, t, ok_font, Rect::new(117, 217, 72, 24), "OK", false, false, false, true, true);
}

pub(super) fn paint(fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, font: &Font, p: &DisplayProperties) {
    let a = &p.appearance;
    let keys = p.show_keys || p.era.always_shows_keys();
    let c = &theme.colors;
    let preview = a.shown.theme(theme_in(p.era, p.colors));
    let inside = dialog::well(fb, PREVIEW, c);
    fb.fill(inside, preview.colors.desktop);
    sample(fb, &preview, fonts);
    let label = |fb: &mut Framebuffer, r: Rect, text: &str, enabled: bool| {
        let at = (r.x, r.y - 17);
        if enabled {
            font.draw_label(fb, at, text, i32::MAX, c.text, keys);
        } else {
            dialog::grayed_label(fb, font, c, at, text, keys);
        }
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
            p.focus == part && keys,
            p.enabled(part),
            keys,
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
            &font.elide(name, r.w - 26),
            p.focus == Part::Field(field) && a.open.is_none(),
            a.open.is_some_and(|(f, _)| f == field),
            keys,
        );
    }
    button(fb, Part::SaveScheme, SAVE, "Sa&ve As...");
    button(fb, Part::DeleteScheme, DELETE, "&Delete");
    let size = Rect::new(226, 326, 57, 21);
    label(fb, size, "Si&ze:", false);
    let inside = dialog::well(fb, size, c);
    fb.fill(inside, c.face);
    for j in 0..2 {
        let r = Rect::new(266, 328 + 8 * j, 15, 8 + j);
        dialog::raised(fb, r, c);
        for k in 0..3 {
            let y = r.y + if j == 0 { 2 + k } else { 5 - k };
            fb.hline(r.x + 8 - k, y + 1, k * 2 + 1, c.highlight);
            fb.hline(r.x + 7 - k, y, k * 2 + 1, c.shadow);
        }
    }
    // Bevel95's measured fonts and sizes are fixed for each look.
    let show_font = matches!(a.role(0), Some(Active | Inactive | Menu | Tip | Selection));
    let face = if !show_font { "" } else if p.era == Era::Win2000 { "Tahoma" } else { "MS Sans Serif" };
    for (r, caption, value) in [
        (Rect::new(24, 373, 197, 21), "&Font:", face),
        (Rect::new(226, 373, 57, 21), "Si&ze:", if show_font { "8" } else { "" }),
    ] {
        label(fb, r, caption, caption == "&Font:");
        super::effects::grayed_combo(fb, theme, font, r, value);
    }
    for (x, glyph) in [(337, "B"), (358, "I")] {
        let r = Rect::new(x, 373, 21, 21);
        dialog::raised(fb, r, c);
        dialog::grayed_label(fb, fonts.bold, c, (x + 6, 377), glyph, false);
    }
    for (i, &r) in SWATCHES.iter().enumerate() {
        if i == 1 && p.era == Era::Win95 { continue; }
        let part = Part::Swatch(i);
        label(fb, r, ["&Color:", "Color &2:", "C&olor:"][i], p.enabled(part));
        let held = p.pressed == Some(part) || a.popup.is_some_and(|(index, _)| index == i);
        if held { fb.frame(r, c.shadow, c.shadow); } else { dialog::raised(fb, r, c); }
        let dx = i32::from(held);
        let x = r.x + 30 + dx;
        fb.vline(x, r.y + 3, 15, c.shadow);
        fb.vline(x + 1, r.y + 3, 15, c.highlight);
        if let Some(role) = a.role(i) {
            let chip = Rect::new(r.x + 5 + dx, r.y + 4 + dx, 22, 13);
            fb.fill(chip, a.shown.get(role));
            fb.frame(chip, c.dark_shadow, c.dark_shadow);
            if p.focus == part && keys {
                focus_dots(fb, theme, r.inset(2, 2, 2, 2), (r.x, r.y));
            }
        }
        for j in 0..3 {
            let y = r.y + 9 + j + dx;
            let arrow = x + 3 + j;
            if !p.enabled(part) {
                fb.hline(arrow + 1, y + 1, 5 - 2 * j, c.highlight);
            }
            fb.hline(arrow, y, 5 - 2 * j, if p.enabled(part) { c.text } else { c.shadow });
        }
    }
    if let Some((field, hover)) = a.open {
        let r = a.drop_rect(field);
        fb.fill(r, c.window);
        fb.frame(r, c.window_text, c.window_text);
        if let Some(scroll) = a.scroll(field) {
            scroll.paint(fb, c, a.top, false, false);
        }
        for (i, row) in a.rows(field) {
            let ink = if i == hover {
                fb.fill(row, c.menu_highlight);
                c.menu_highlight_text
            } else {
                c.window_text
            };
            font.draw(fb, row.x + 2, row.y, &font.elide(a.name(field, i), row.w - 4), ink);
            if i == hover {
                focus_dots(fb, theme, row, (row.x, row.y));
            }
        }
    }
    a.paint_grid(fb, theme, font);
}

// The classic Color dropdown has five rows of four swatches and an Other... button.
const CHIPS: [u32; 20] = [
    0xffffff, 0x000000, 0xc0c0c0, 0x808080,
    0xff0000, 0x800000, 0xffff00, 0x808000,
    0x00ff00, 0x008000, 0x00ffff, 0x008080,
    0x0000ff, 0x000080, 0xff00ff, 0x800080,
    0xffffe1, 0x1084d0, 0xd4d0c8, 0x3a6ea5,
];
pub(super) const OTHER: usize = CHIPS.len();

fn grid(index: usize) -> Rect {
    let r = SWATCHES[index];
    Rect::new(r.x.min(404 - 98), r.y - 147, 98, 147)
}

fn chip(index: usize, i: usize) -> Rect {
    let r = grid(index);
    if i == OTHER {
        Rect::new(r.x + 3, r.y + 120, 92, 24)
    } else {
        Rect::new(r.x + 3 + (i % 4) as i32 * 23, r.y + 3 + (i / 4) as i32 * 23, 23, 23)
    }
}

impl Appearance {
    pub fn open_colors(&mut self, index: usize) {
        if let Some(role) = self.role(index) {
            let at = CHIPS.iter().position(|&v| crate::theme::rgb(v) == self.shown.get(role)).unwrap_or(OTHER);
            self.popup = Some((index, at));
        }
    }

    pub(super) fn take_chip(&mut self, i: usize) -> Option<Part> {
        let (index, _) = self.popup.take()?;
        if i == OTHER {
            return Some(Part::OtherColor(index));
        }
        if let Some(role) = self.role(index) {
            self.shown.set(role, CHIPS[i]);
        }
        None
    }

    pub(super) fn popup_key(&mut self, key: Key) -> Option<Part> {
        let (_, at) = self.popup.as_mut()?;
        match key {
            Key::Left => *at = at.saturating_sub(1),
            Key::Right => *at = (*at + 1).min(OTHER),
            Key::Up => *at = at.saturating_sub(4),
            Key::Down => *at = (*at + 4).min(OTHER),
            Key::Home => *at = 0,
            Key::End => *at = OTHER,
            Key::Space | Key::Enter => {
                let i = *at;
                return self.take_chip(i);
            }
            Key::Escape | Key::Tab => self.popup = None,
            _ => {}
        }
        None
    }

    fn paint_grid(&self, fb: &mut Framebuffer, theme: &Theme, font: &Font) {
        let Some((index, at)) = self.popup else { return };
        let c = &theme.colors;
        let r = grid(index);
        fb.fill(r, c.face);
        dialog::raised(fb, r, c);
        for (i, &color) in CHIPS.iter().enumerate() {
            let cell = chip(index, i);
            let inner = dialog::well(fb, cell.inset(1, 1, 1, 1), c);
            fb.fill(inner, crate::theme::rgb(color));
            if i == at { fb.frame(cell, c.text, c.text); }
        }
        dialog::push_button(fb, theme, font, chip(index, OTHER), "&Other...", false, false, at == OTHER, true, true);
    }
}
