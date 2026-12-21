//! Display Properties > Appearance. All edits live in the sheet up to Apply or OK.
//! Geometry at 96 dpi, compared pixel by pixel with each Reference PC's Appearance tab as it opens
//! (docs/theme-spec.md, "Classic color schemes").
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
/// The most schemes of a person's own kept for one look (Save As... refuses more).
pub const MOST_SAVED: usize = 50;
/// Rows an open list shows: the Scheme list 13 (98's Reference PC: 171 pixels below the box),
/// the Item list 10 (its combo box's height in desk.cpl's template, 100 units against 120).
fn visible(field: Field) -> usize {
    match field {
        Scheme => 13,
        Item => 10,
    }
}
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
    // Windows' list has no items for the four bevel colours (98's Reference PC): they follow
    // 3D Objects, and a scheme sets them.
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

    /// A name Save As... takes: not empty, at most 64 characters, none of the settings line's
    /// separators, not a name the list has; and at most `MOST_SAVED` of the person's own schemes
    /// in a look, so that settings.txt's line keeps a bounded length (about 17 KB at the most).
    pub fn can_save(&self, name: &str) -> bool {
        self.schemes.len() - self.builtins < MOST_SAVED
            && !name.trim().is_empty() && name.chars().count() <= 64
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
                // The first of equal schemes: "Windows Standard" before its size variants.
                .or_else(|| self.schemes.iter().position(|s| s.1 == self.shown)).unwrap_or(self.schemes.len()),
            Item => self.item,
        }
    }

    /// What the Scheme box shows: the scheme whose colours the sheet shows now (the one chosen or
    /// saved in this sitting, else the first of the list with exactly these colours: "Windows
    /// Standard" for the look untouched), or nothing once the colours equal no scheme, as the
    /// originals' box went blank at the first changed colour.
    pub fn scheme_name(&self) -> &str {
        self.name(Scheme, self.selected(Scheme))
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
            // The chosen row at the top, unless the list ends first (98's Reference PC).
            self.top = at.min(self.count(field).saturating_sub(visible(field)));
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
            Key::PageUp => at.saturating_sub(visible(field)),
            Key::PageDown => (at + visible(field)).min(last),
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
            self.top = self.top.clamp(i.saturating_sub(visible(field) - 1), i);
            self.open = Some((field, i));
        } else {
            self.choose(field, i);
        }
    }

    /// An open list: below its box, as wide, a black frame around its rows (the Reference PCs).
    fn list_rect(&self, field: Field) -> Rect {
        let r = field.rect();
        let h = self.count(field).min(visible(field)) as i32 * ROW + 2;
        Rect::new(r.x, r.bottom(), r.w, h)
    }

    /// What reaches past the window while open: the open list, or the colour grid.
    pub(super) fn drop_rect(&self) -> Option<Rect> {
        if let Some((index, _)) = self.popup {
            return Some(grid(index));
        }
        self.open.map(|(field, _)| self.list_rect(field))
    }

    pub(super) fn scroll(&self, field: Field) -> Option<ScrollBar> {
        let r = self.list_rect(field);
        (self.count(field) > visible(field)).then_some(ScrollBar {
            bar: Rect::new(r.right() - 17, r.y + 1, 16, r.h - 2),
            total: self.count(field), page: visible(field),
        })
    }

    fn rows(&self, field: Field) -> impl Iterator<Item = (usize, Rect)> {
        let r = self.list_rect(field);
        let width = r.w - 2 - if self.scroll(field).is_some() { 16 } else { 0 };
        (self.top..self.count(field)).take(visible(field)).enumerate().map(move |(n, i)| {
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
const BACK: Rect = Rect::new(35, 70, 317, 151);
const FRONT: Rect = Rect::new(39, 93, 335, 133);
const MESSAGE: Rect = Rect::new(47, 178, 213, 69);
const MENU: Rect = Rect::new(43, 115, 327, 19);
const CLIENT: Rect = Rect::new(43, 134, 327, 88);

fn title(r: Rect) -> Rect {
    let inset = if r == MESSAGE { 3 } else { 4 };
    Rect::new(r.x + inset, r.y + inset, r.w - inset * 2, 18)
}

/// A push button's edge (the colour buttons, the spin buttons): light and white above and left,
/// shadow and dark shadow below and right, the lower and right lines owning the corners.
fn button_edge(fb: &mut Framebuffer, r: Rect, c: &crate::theme::Colors) {
    for (i, top_left, bottom_right) in [(0, c.light, c.dark_shadow), (1, c.highlight, c.shadow)] {
        let (x, y, right, bottom) = (r.x + i, r.y + i, r.right() - 1 - i, r.bottom() - 1 - i);
        fb.hline(x, y, right - x, top_left);
        fb.vline(x, y, bottom - y, top_left);
        fb.hline(x, bottom, right - x + 1, bottom_right);
        fb.vline(right, y, bottom - y + 1, bottom_right);
    }
}

fn selected(era: Era) -> Rect {
    // 17 rows high, one below the menu bar's top (the Reference PCs).
    if era == Era::Win2000 { Rect::new(140, 116, 53, 17) } else { Rect::new(141, 116, 54, 17) }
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
                rect.x -= 1;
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
    let dx = 94;
    font.draw(fb, dx + 1, 118, "Disabled", c.highlight);
    font.draw(fb, dx, 117, "Disabled", c.shadow);
    if t.era == Era::Win95 {
        fb.fill(sel, c.menu_highlight);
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
            // 95 dithers the track; 98 and 2000 draw it plain (the Reference PCs).
            fb.set(x, y, if t.era != Era::Win95 { c.face } else if (x + y) % 2 == 0 { c.highlight } else { c.face });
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
        // The Font row's labels sit one row lower over their boxes (the Reference PCs).
        let at = (r.x, r.y - if r.y == 373 { 16 } else { 17 });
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
    // The grayed spin buttons as the Reference PCs draw them: two 15 x 8 buttons a row apart,
    // each with a grayed two-row arrow (its white copy one pixel right and down, under it).
    for (y, up) in [(328, true), (337, false)] {
        let r = Rect::new(266, y, 15, 8);
        button_edge(fb, r, c);
        let rows: [(i32, i32, i32); 2] = if up { [(7, 3, 1), (6, 4, 3)] } else { [(6, 3, 3), (7, 4, 1)] };
        for (dx, dy, w) in rows {
            fb.hline(r.x + dx + 1, r.y + dy + 1, w, c.highlight);
        }
        for (dx, dy, w) in rows {
            fb.hline(r.x + dx, r.y + dy, w, c.shadow);
        }
    }
    // Bevel95's measured fonts and sizes are fixed for each look.
    let show_font = matches!(a.role(0), Some(Active | Inactive | Menu | Tip | Selection));
    let face = if !show_font { "" } else if p.era == Era::Win2000 { "Tahoma" } else { "MS Sans Serif" };
    for (r, caption, value) in [
        (Rect::new(24, 373, 197, 21), "&Font:", face),
        // The Font row's own access keys: "Siz&e:" (the Item row's has "Si&ze:").
        (Rect::new(226, 373, 57, 21), "Siz&e:", if show_font { "8" } else { "" }),
    ] {
        // 95 and 98 leave the Font label black while its box is grayed; 2000 grays it too.
        label(fb, r, caption, caption == "&Font:" && p.era != Era::Win2000);
        super::effects::grayed_combo(fb, theme, font, r, value);
    }
    // Bold and Italic, grayed: the bold B, and the italic I as each Reference PC draws it (one
    // slanted pixel line; the stored letters have no italic).
    for x in [337, 358] {
        dialog::raised(fb, Rect::new(x, 373, 21, 21), c);
    }
    dialog::grayed_label(fb, fonts.bold, c, (343, 378), "B", false);
    let italic: &[(i32, i32)] = if p.era == Era::Win2000 {
        &[(369, 383), (369, 384), (369, 385), (368, 386)]
    } else {
        &[(370, 378), (370, 379), (369, 380), (369, 381), (368, 382), (368, 383), (367, 384), (367, 385), (366, 386)]
    };
    for &(x, y) in italic {
        fb.set(x + 1, y + 1, c.highlight);
    }
    for &(x, y) in italic {
        fb.set(x, y, c.shadow);
    }
    for (i, &r) in SWATCHES.iter().enumerate() {
        if i == 1 && p.era == Era::Win95 { continue; }
        let part = Part::Swatch(i);
        // The captions of desk.cpl's own dialog template (98 and 2000 alike; 95 has no Color 2).
        label(fb, r, ["Co&lor:", "Color &2:", "Colo&r:"][i], p.enabled(part));
        let held = p.pressed == Some(part) || a.popup.is_some_and(|(index, _)| index == i);
        if held { fb.frame(r, c.shadow, c.shadow); } else { button_edge(fb, r, c); }
        let dx = i32::from(held);
        let x = r.x + 30 + dx;
        fb.vline(x, r.y + 4 + dx, 13, c.shadow);
        fb.vline(x + 1, r.y + 4 + dx, 13, c.highlight);
        if let Some(role) = a.role(i) {
            let chip = Rect::new(r.x + 5 + dx, r.y + 4 + dx, 22, 13);
            fb.fill(chip, a.shown.get(role));
            // Black on every Reference PC (2000's dark shadow is 404040).
            fb.frame(chip, c.text, c.text);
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
    a.paint_open(fb, theme, font);
}

// The Color button's drop-down (98's Reference PC, 2026-12-21): the twenty colours of Windows'
// static palette, four to a row, then Other... under a separator line.
const CHIPS: [u32; 20] = [
    0xffffff, 0x000000, 0xc0c0c0, 0x808080,
    0xff0000, 0x800000, 0xffff00, 0x808000,
    0x00ff00, 0x008000, 0x00ffff, 0x008080,
    0x0000ff, 0x000080, 0xff00ff, 0x800080,
    0xc0dcc0, 0xa6caf0, 0xfffbf0, 0xa0a0a4,
];
pub(super) const OTHER: usize = CHIPS.len();

/// The drop-down: 78 x 121, its top-left corner at the button's bottom-left one.
fn grid(index: usize) -> Rect {
    let r = SWATCHES[index];
    Rect::new(r.x, r.bottom(), 78, 121)
}

/// A colour's place (18 x 18: its 16 x 16 well and the ring a chosen colour gets), or Other...
fn chip(index: usize, i: usize) -> Rect {
    let r = grid(index);
    if i == OTHER {
        Rect::new(r.x + 3, r.y + 99, 62, 18)
    } else {
        Rect::new(r.x + 3 + (i % 4) as i32 * 18, r.y + 3 + (i / 4) as i32 * 18, 18, 18)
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

    /// The open list or the colour grid, in the window's coordinates (`DisplayWindow::paint_drop`
    /// copies it out where it reaches past the window).
    pub(super) fn paint_open(&self, fb: &mut Framebuffer, theme: &Theme, font: &Font) {
        let c = &theme.colors;
        if let Some((field, hover)) = self.open {
            let r = self.list_rect(field);
            fb.fill(r, c.window);
            fb.frame(r, c.window_text, c.window_text);
            if let Some(scroll) = self.scroll(field) {
                scroll.paint(fb, c, self.top, false, false);
            }
            for (i, row) in self.rows(field) {
                let ink = if i == hover {
                    fb.fill(row, c.menu_highlight);
                    c.menu_highlight_text
                } else {
                    c.window_text
                };
                font.draw(fb, row.x + 2, row.y, &font.elide(self.name(field, i), row.w - 4), ink);
                if i == hover {
                    focus_dots(fb, theme, row, (row.x, row.y));
                }
            }
        }
        self.paint_grid(fb, theme, font);
    }

    fn paint_grid(&self, fb: &mut Framebuffer, theme: &Theme, font: &Font) {
        let Some((index, at)) = self.popup else { return };
        let c = &theme.colors;
        let r = grid(index);
        fb.fill(r, c.face);
        button_edge(fb, r, c);
        for (i, &color) in CHIPS.iter().enumerate() {
            let place = chip(index, i);
            let (x, y) = (place.x + 1, place.y + 1);
            if i == at {
                // The chosen colour: black, white and black rings instead of the well.
                fb.frame(place, c.text, c.text);
                fb.frame(Rect::new(x, y, 16, 16), c.highlight, c.highlight);
                fb.frame(Rect::new(x + 1, y + 1, 14, 14), c.text, c.text);
                fb.fill(Rect::new(x + 2, y + 2, 12, 12), crate::theme::rgb(color));
            } else {
                let inner = dialog::well(fb, Rect::new(x, y, 16, 16), c);
                fb.fill(inner, crate::theme::rgb(color));
            }
        }
        // The separator over Other...
        fb.hline(r.x + 4, r.y + 95, 69, c.shadow);
        fb.set(r.x + 73, r.y + 95, c.highlight);
        fb.hline(r.x + 4, r.y + 96, 70, c.highlight);
        // Other...: its letters one row lower than a push button's centring puts them (98's PC).
        let other = chip(index, OTHER);
        dialog::push_button(fb, theme, font, other, "", false, false, at == OTHER, true, true);
        let x = other.x + (other.w - font.measure("Other...")) / 2;
        font.draw_label(fb, (x, other.y + 2), "&Other...", i32::MAX, c.text, true);
    }
}

/// The Scheme box as the originals kept it (the person's brief of 2026-12-21).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Depth;

    /// A colour no scheme of any look has.
    const ODD: u32 = 0x123457;

    fn index(a: &Appearance, name: &str) -> usize {
        a.schemes.iter().position(|s| s.0 == name).unwrap_or_else(|| panic!("{name} in the list"))
    }

    /// Untouched, the box shows "Windows Standard" (no saved colours, or saved colours that are
    /// the look's own).
    #[test]
    fn the_look_untouched_shows_windows_standard() {
        for era in Era::ALL {
            assert_eq!(Appearance::new(era, None).scheme_name(), "Windows Standard", "{era:?}");
            assert_eq!(Appearance::new(era, Some(Palette::standard(era))).scheme_name(), "Windows Standard", "{era:?}");
        }
    }

    /// Saved colours equal to a scheme show that scheme's name; equal to one of the person's own
    /// schemes, that scheme's name; one saved in this sitting, its name.
    #[test]
    fn colours_equal_to_a_scheme_show_its_name() {
        for era in Era::ALL {
            for (name, palette) in schemes(era) {
                let a = Appearance::new(era, Some(palette));
                // Equal schemes (a size variant has the colours of its scheme): the first of them.
                let first = schemes(era).into_iter().find(|s| s.1 == palette).unwrap().0;
                assert_eq!(a.scheme_name(), first, "{era:?} {name}");
            }
            let mut own = Palette::standard(era);
            own.set(Role::Desktop, ODD);
            let mut a = Appearance::new(era, Some(own));
            a.load_schemes(&format!("{} = Mine:{}", crate::appearance::schemes_key(era), own.setting()));
            assert_eq!(a.scheme_name(), "Mine", "{era:?}: the person's own scheme");
            // Saved in this sitting: its name, even when a built-in scheme has the same colours.
            let mut a = Appearance::new(era, None);
            a.choose(Scheme, index(&a, "Brick"));
            a.save_as("My Brick");
            assert_eq!(a.scheme_name(), "My Brick", "{era:?}");
        }
    }

    /// One item's colour changed so that the colours equal no scheme: the box is blank at once,
    /// for every item and colour button of the list, from a built-in scheme and from one's own.
    #[test]
    fn a_changed_colour_leaves_the_box_blank() {
        for era in Era::ALL {
            for start in ["Windows Standard", "Brick"] {
                for (item, entry) in ITEMS.iter().enumerate() {
                    for button in 0..3 {
                        let mut a = Appearance::new(era, None);
                        a.choose(Scheme, index(&a, start));
                        assert_eq!(a.scheme_name(), start);
                        a.item = item;
                        let Some(role) = a.role(button) else { continue };
                        a.shown.set(role, ODD);
                        assert_eq!(a.scheme_name(), "", "{era:?} {start}: {} colour {button}", entry.0);
                    }
                }
            }
            // Through the colour button's grid, as a click does: a colour the scheme does not have.
            let mut a = Appearance::new(era, None);
            a.item = ITEMS.iter().position(|i| i.0 == "Desktop").unwrap();
            a.open_colors(0);
            let pink = CHIPS.iter().position(|&c| c == 0xff00ff).unwrap();
            assert_eq!(a.take_chip(pink), None);
            assert_eq!(a.scheme_name(), "");
            // The person's own scheme, changed: blank too.
            let mut own = Palette::standard(era);
            own.set(Role::Desktop, ODD);
            let mut a = Appearance::new(era, Some(own));
            a.load_schemes(&format!("{} = Mine:{}", crate::appearance::schemes_key(era), own.setting()));
            a.shown.set(Role::Window, ODD);
            assert_eq!(a.scheme_name(), "");
        }
    }

    /// Back to "Windows Standard" and Apply: exactly the look as it was (the colours, at every
    /// colour mode), and settings.txt keeps no appearance line; nothing else in it changes.
    #[test]
    fn windows_standard_and_apply_bring_back_the_look_as_it_was() {
        for era in Era::ALL {
            let brick = schemes(era).into_iter().find(|s| s.0 == "Brick").unwrap().1;
            let mut a = Appearance::new(era, Some(brick));
            assert_eq!(a.scheme_name(), "Brick");
            a.choose(Scheme, index(&a, "Windows Standard"));
            assert_eq!(a.scheme_name(), "Windows Standard");
            assert_eq!(a.shown, Palette::standard(era));
            assert!(a.changed(), "{era:?}: Apply has something to do");
            for depth in Depth::ALL {
                let base = crate::theme::theme_in(era, depth);
                assert_eq!(a.shown.theme(base).colors, base.colors, "{era:?} {depth:?}: the look exactly as without colours of one's own");
            }
            let key = crate::appearance::key(era);
            let before = format!("look = x\n{key} = {}\ncolors = true\n", brick.setting());
            let after = crate::appearance::settings_with(&before, era, a.shown, a.edited_schemes().as_deref());
            assert_eq!(after, "look = x\ncolors = true\n", "{era:?}: the appearance line removed, nothing else");
            let (cfg, _) = crate::config::parse(&after);
            assert_eq!(cfg.appearance[era as usize], None);
            a.mark_applied();
            assert!(!a.changed());
            // A new start reads no colours of one's own: the box shows "Windows Standard" again.
            assert_eq!(Appearance::new(era, cfg.appearance[era as usize]).scheme_name(), "Windows Standard");
        }
    }
}
