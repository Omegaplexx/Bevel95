//! The Appearance page's Save Scheme and Delete Scheme dialogs. Changes to the list
//! are staged in Display Properties alongside the palette, until Apply or OK.
use super::appearance::Appearance;
use crate::dialog;
use crate::edit::{self, Edit};
use crate::fb::{Framebuffer, Rect};
use crate::kit::{self, Effect, Form, Key, Mods, Press};
use crate::text::Fonts;
use crate::theme::Theme;
use crate::window::{self, ButtonLook, Frame, TitleButton};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part { Name, Ok, Cancel, Close }

const FIELD: Rect = Rect::new(14, 53, 255, 21);
const OK: Rect = Rect::new(113, 86, 75, 23);
const CANCEL: Rect = Rect::new(194, 86, 75, 23);

pub struct SchemeDialog {
    name: Edit,
    pub delete: bool,
    focus: Part,
    pressed: Option<Part>,
    caret: bool,
    copy: Option<String>,
    keys: bool,
}

impl SchemeDialog {
    pub fn new(delete: Option<&str>) -> Self {
        Self {
            name: Edit::new(delete.unwrap_or("")).with_rule(Some(64), edit::Allow::Any),
            delete: delete.is_some(),
            focus: if delete.is_some() { Part::Cancel } else { Part::Name },
            pressed: None, caret: true, copy: None, keys: false,
        }
    }

    pub fn commit(&self, a: &mut Appearance) -> bool {
        let name = self.name.text.trim();
        if self.delete && a.deletable() == Some(name) {
            a.delete();
        } else if !self.delete && a.can_save(name) {
            a.save_as(name);
        } else {
            return false;
        }
        true
    }
}

impl Form for SchemeDialog {
    type Part = Part;
    fn title(&self) -> &str { if self.delete { "Delete Scheme" } else { "Save Scheme" } }
    fn size(&self) -> (i32, i32) { (283, 123) }
    fn layout(&mut self, _: &Fonts) {}
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let c = &theme.colors;
        let close = ButtonLook {
            button: TitleButton::Close, rect: self.rect(Part::Close).unwrap(),
            pressed: self.pressed == Some(Part::Close), enabled: true,
        };
        window::paint_frame(fb, theme, fonts, &Frame {
            era: theme.era, title: self.title(), icon: None, active: true, buttons: &[close],
        });
        let font = fonts.regular;
        if self.delete {
            font.draw(fb, 14, 35, "Delete this color scheme?", c.text);
            font.draw(fb, 14, 55, &font.elide(&self.name.text, FIELD.w), c.text);
        } else {
            font.draw_label(fb, (14, 35), "Save scheme &as:", FIELD.w, c.text, self.keys);
            dialog::well(fb, FIELD, c);
            edit::paint_line(fb, font, &self.name, 17, 56, FIELD.w - 6, self.has_caret(), self.caret, c);
        }
        for (part, rect, text) in [(Part::Ok, OK, "OK"), (Part::Cancel, CANCEL, "Cancel")] {
            dialog::push_button(fb, theme, font, rect, text, self.enter() == part, self.pressed == Some(part),
                self.focus == part, self.enabled(part), self.keys);
        }
    }
    fn rect(&self, part: Part) -> Option<Rect> {
        match part {
            Part::Name => (!self.delete).then_some(FIELD),
            Part::Ok => Some(OK),
            Part::Cancel => Some(CANCEL),
            Part::Close => Some(window::title_button_rect(self.size().0, TitleButton::Close)),
        }
    }
    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        [Part::Name, Part::Ok, Part::Cancel, Part::Close].into_iter().find(|&p| self.rect(p).is_some_and(|r| r.contains(x, y)))
    }
    fn enabled(&self, p: Part) -> bool { p != Part::Ok || !self.name.text.trim().is_empty() }
    fn focus(&self) -> Part { self.focus }
    fn set_focus(&mut self, p: Part) {
        if p == Part::Name { self.name.select_all(); }
        self.focus = p;
    }
    fn tab_stops(&self) -> Vec<Part> {
        [Part::Name, Part::Ok, Part::Cancel].into_iter().filter(|&p| self.rect(p).is_some() && self.enabled(p)).collect()
    }
    fn set_pressed(&mut self, p: Option<Part>) { self.pressed = p; }
    fn show_keys(&mut self) { self.keys = true; }
    fn enter(&self) -> Part { if self.focus == Part::Cancel { Part::Cancel } else { Part::Ok } }
    fn escape(&self) -> Part { Part::Cancel }
    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        if !self.has_caret() { return None; }
        Some(kit::field_key(&mut self.name, key, mods, &mut self.copy)?.effects)
    }
    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.has_caret() { self.name.type_char(ch); }
        Vec::new()
    }
    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        if !self.delete && ch.eq_ignore_ascii_case(&'a') { self.set_focus(Part::Name); }
        Vec::new()
    }
    fn space(&mut self) -> Vec<Effect<Part>> {
        if self.has_caret() { Vec::new() } else { kit::activate(self, self.focus) }
    }
    fn press(&mut self, part: Option<Part>, x: i32, _: i32) -> Press<Part> {
        let Some(p) = part else { return Press::Nothing };
        if !self.enabled(p) { return Press::Done; }
        if p != Part::Close { self.focus = p; }
        if p == Part::Name {
            self.name.press(self.name.index_at_in(crate::text::ms_sans_serif(), x - FIELD.x - 3), false);
            return Press::Done;
        }
        Press::Hold(p)
    }
    fn paste(&mut self, s: &str) { if self.has_caret() { self.name.paste(s); } }
    fn take_copy(&mut self) -> Option<String> { self.copy.take() }
    fn has_caret(&self) -> bool { self.focus == Part::Name }
    fn blink(&mut self, on: bool) { self.caret = on; }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::{Role, schemes_key};
    use crate::theme::Era;

    #[test]
    fn appearance_named_schemes_round_trip_and_cannot_replace_a_builtin() {
        let mut a = Appearance::new(Era::Win95, None);
        let mut dialog = SchemeDialog::new(None);
        dialog.paste("windows standard");
        assert!(!dialog.commit(&mut a));
        assert!(a.deletable().is_none());
        assert!(!a.changed());
        a.shown.set(Role::Window, 0xab34cd);
        let mut dialog = SchemeDialog::new(None);
        for ch in "My Colors".chars() { dialog.typed(ch); }
        assert!(dialog.commit(&mut a));
        let line = format!("{} = {}", schemes_key(Era::Win95), a.edited_schemes().unwrap());
        assert!(crate::config::parse(&line).1.is_empty());
        let mut reopened = Appearance::new(Era::Win95, Some(a.shown));
        reopened.load_schemes(&line);
        assert_eq!(reopened.deletable(), Some("My Colors"));
        assert!(!reopened.changed());
        let mut other = Appearance::new(Era::Win98, Some(a.shown));
        other.load_schemes(&line);
        assert!(other.deletable().is_none());
        assert!(SchemeDialog::new(reopened.deletable()).commit(&mut reopened));
        assert_eq!(reopened.edited_schemes().as_deref(), Some(""));
        assert!(reopened.changed());
        assert_eq!(reopened.shown, a.shown);
    }

    /// The person's own schemes are bounded, so settings.txt's line is; a longer hand-made line
    /// keeps only the first ones, and odd or repeated names are left out without losing the rest.
    #[test]
    fn named_schemes_are_bounded_and_odd_entries_are_skipped() {
        use super::super::appearance::MOST_SAVED;
        let mut a = Appearance::new(Era::Win98, None);
        for i in 0..MOST_SAVED {
            a.shown.set(Role::Window, i as u32);
            let mut dialog = SchemeDialog::new(None);
            dialog.paste(&format!("Mine {i}"));
            assert!(dialog.commit(&mut a), "scheme {i}");
        }
        let mut dialog = SchemeDialog::new(None);
        dialog.paste("One too many");
        assert!(!dialog.commit(&mut a));
        let list = a.edited_schemes().unwrap();
        assert!(list.len() < 17_000, "{} bytes", list.len());
        let colors = a.shown.setting();
        let line = format!(
            "{} = {list}|Mine 0:{colors}|broken|Bad:12|{}:{colors}|Over:{colors}",
            schemes_key(Era::Win98),
            "x".repeat(65)
        );
        let mut reopened = Appearance::new(Era::Win98, None);
        reopened.load_schemes(&line);
        assert_eq!(reopened.edited_schemes(), None, "the same {MOST_SAVED}, nothing else");
    }
}
