//! Classic Display Properties colours. Keep the full RGB values even on a reduced-colour
//! display. Changing colour depth must never destroy a person's choices.
use crate::theme::{BarStyle, Era, Theme, rgb};

mod schemes;

/// The order is also the order in settings.txt. Append new roles at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Desktop,
    Face,
    Text,
    Light,
    Highlight,
    Shadow,
    DarkShadow,
    Active,
    ActiveEnd,
    ActiveText,
    Inactive,
    InactiveEnd,
    InactiveText,
    Window,
    WindowText,
    Menu,
    MenuText,
    Selection,
    SelectionText,
    Tip,
    TipText,
}
use Role::*;

const COUNT: usize = TipText as usize + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette([u32; COUNT]);

impl Palette {
    pub fn standard(era: Era) -> Self {
        let c = crate::theme::theme(era).colors;
        let (end, inactive_end) = match era {
            Era::Win95 => (0x000080, 0x808080),
            Era::Win98 => (0x1084d0, 0xb5b5b5),
            Era::Win2000 => (0xa6caf0, 0xc0c0c0),
        };
        Self([
            c.desktop,
            c.face,
            c.text,
            c.light,
            c.highlight,
            c.shadow,
            c.dark_shadow,
            c.menu_highlight,
            rgb(end),
            rgb(0xffffff),
            rgb(0x808080),
            rgb(inactive_end),
            c.face,
            rgb(0xffffff),
            c.text,
            c.face,
            c.text,
            c.menu_highlight,
            c.menu_highlight_text,
            c.tip_face,
            c.tip_text,
        ])
    }

    pub fn get(self, role: Role) -> u32 {
        self.0[role as usize]
    }

    pub fn set(&mut self, role: Role, value: u32) {
        let value = rgb(value);
        if self.get(role) == value {
            return;
        }
        if role == Face {
            // Keep an independently chosen menu colour. Derive bevels from the new surface
            // so it still reads as raised, including on very dark surfaces.
            if self.get(Menu) == self.get(Face) {
                self.set(Menu, value);
            }
            let mix = |towards: u32, percent: u32| {
                let channel = |shift: u32| (((value >> shift) & 255) * (100 - percent) + towards * percent) / 100;
                rgb(channel(16) << 16 | channel(8) << 8 | channel(0))
            };
            self.set(Light, mix(255, 25));
            self.set(Highlight, mix(255, 55));
            self.set(Shadow, mix(0, 35));
            self.set(DarkShadow, mix(0, 80));
        }
        self.0[role as usize] = value;
    }

    pub fn setting(self) -> String {
        self.0.map(|v| format!("{:06x}", v & 0xffffff)).join(",")
    }

    pub fn parse(value: &str) -> Option<Self> {
        let mut parts = value.split(',');
        let mut colors = [0; COUNT];
        for color in &mut colors {
            let part = parts.next()?;
            if part.len() != 6 || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            *color = rgb(u32::from_str_radix(part, 16).ok()?);
        }
        parts.next().is_none().then_some(Self(colors))
    }

    /// Only an applied palette changes a real window. The preview calls this on its own copy.
    pub fn theme(self, base: &Theme) -> Theme {
        let mut t = *base;
        if t.bar_style != BarStyle::Classic || self == Self::standard(t.era) {
            return t;
        }
        let color = |role| crate::colors16::line(base, self.get(role));
        let c = &mut t.colors;
        c.desktop = color(Desktop);
        c.face = color(Face);
        c.text = color(Text);
        c.clock_text = c.text;
        c.light = color(Light);
        c.highlight = color(Highlight);
        c.inner_highlight = c.highlight;
        c.etch = c.highlight;
        c.shadow = color(Shadow);
        c.dark_shadow = color(DarkShadow);
        c.menu_highlight = color(Selection);
        c.menu_highlight_text = color(SelectionText);
        c.flash_face = c.menu_highlight;
        c.flash_text = c.menu_highlight_text;
        c.window = color(Window);
        c.window_text = color(WindowText);
        c.menu = color(Menu);
        c.menu_text = color(MenuText);
        c.tip_face = color(Tip);
        c.tip_text = color(TipText);
        c.captions = Some([
            [color(Active), color(ActiveEnd), color(ActiveText)],
            [color(Inactive), color(InactiveEnd), color(InactiveText)],
        ]);
        t
    }
}

pub fn key(era: Era) -> &'static str {
    match era {
        Era::Win95 => "appearance_win95",
        Era::Win98 => "appearance_win98",
        Era::Win2000 => "appearance_win2000",
    }
}

pub fn schemes_key(era: Era) -> &'static str {
    match era {
        Era::Win95 => "schemes_win95",
        Era::Win98 => "schemes_win98",
        Era::Win2000 => "schemes_win2000",
    }
}

/// What Apply leaves in settings.txt (`text`) for `era`: the colours `palette` on the look's
/// `appearance_*` line, or no such line at all when they are Windows Standard (the look exactly as
/// Bevel95 draws it without one); the person's own schemes `schemes` on the `schemes_*` line when
/// they changed (None: the line as it was; empty: none left, the line goes). Every other line stays.
pub fn settings_with(text: &str, era: Era, palette: Palette, schemes: Option<&str>) -> String {
    let text = if palette == Palette::standard(era) {
        crate::config::without_setting(text, key(era))
    } else {
        crate::config::with_setting(text, key(era), &palette.setting())
    };
    match schemes {
        None => text,
        Some("") => crate::config::without_setting(&text, schemes_key(era)),
        Some(list) => crate::config::with_setting(&text, schemes_key(era), list),
    }
}

/// The look's own Windows' table (`schemes.rs`: read off that Reference PC).
fn table(era: Era) -> &'static [(&'static str, [u32; COUNT])] {
    match era {
        Era::Win95 => schemes::WIN95,
        Era::Win98 => schemes::WIN98,
        Era::Win2000 => schemes::WIN2000,
    }
}

/// Every scheme the look's Windows offered, in its Scheme box's order. "Windows Standard" is the
/// look as Bevel95 draws it, so that choosing it always leads back to the look as it was.
pub fn schemes(era: Era) -> Vec<(&'static str, Palette)> {
    table(era)
        .iter()
        .map(|&(name, values)| {
            let palette = if name == "Windows Standard" { Palette::standard(era) } else { Palette(values.map(rgb)) };
            (name, palette)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Depth, theme_in};
    #[test]
    fn palettes_round_trip_without_affecting_other_eras() {
        for era in Era::ALL {
            for (_, palette) in schemes(era) {
                let (cfg, warnings) = crate::config::parse(&format!("{} = {}", key(era), palette.setting()));
                assert!(warnings.is_empty());
                assert_eq!(cfg.appearance[era as usize], Some(palette));
                assert_eq!(cfg.appearance.iter().flatten().count(), 1);
            }
        }
        for bad in ["", "ffff", "ff0000", &"ffffff,".repeat(COUNT), &"+fffff,".repeat(COUNT)] {
            assert!(Palette::parse(bad).is_none());
        }
    }

    /// Each look offers its own Windows' list and nothing else (the Reference PCs' registry,
    /// 2026-12-21): 95 had no High Contrast #1 or #2, only 2000 had Windows Classic, and no
    /// look offers Windows 3.1's schemes.
    #[test]
    fn each_look_offers_its_own_windows_schemes() {
        let names = |era| schemes(era).into_iter().map(|s| s.0).collect::<Vec<_>>();
        assert_eq!(names(Era::Win95).len(), 27);
        assert_eq!(names(Era::Win98).len(), 33);
        assert_eq!(names(Era::Win2000).len(), 36);
        assert!(!names(Era::Win95).iter().any(|n| n.starts_with("High Contrast #")));
        assert!(names(Era::Win98).contains(&"High Contrast #2 (large)"));
        assert!(names(Era::Win2000).contains(&"Windows Classic"));
        for era in Era::ALL {
            let list = names(era);
            assert!(!list.contains(&"Hotdog Stand"));
            assert_eq!(list.iter().filter(|n| **n == "Windows Standard").count(), 1);
            let mut sorted = list.clone();
            sorted.sort_by_key(|n| n.to_ascii_lowercase());
            assert_eq!(list, sorted, "the Scheme box's order");
        }
        assert_eq!(names(Era::Win95)[0], "Brick");
    }

    /// The PCs' own "Windows Standard" entries against the look Bevel95 draws, role by role:
    /// equal but for 98's caption ends (its own entry stores solid captions, where the
    /// installed 98 shows the gradient Bevel95 draws).
    #[test]
    fn windows_standard_is_the_look_as_drawn() {
        for era in Era::ALL {
            let own = table(era).iter().find(|s| s.0 == "Windows Standard").unwrap().1.map(rgb);
            let drawn = Palette::standard(era).0;
            for (i, (a, b)) in own.iter().zip(drawn.iter()).enumerate() {
                let end = i == ActiveEnd as usize || i == InactiveEnd as usize;
                if !(era == Era::Win98 && end) {
                    assert_eq!(a, b, "{era:?} role {i}");
                }
            }
        }
    }

    #[test]
    fn standard_keeps_depth_specific_colours_and_edits_are_independent() {
        for era in Era::ALL {
            let mut p = Palette::standard(era);
            for depth in Depth::ALL {
                let base = theme_in(era, depth);
                assert_eq!(p.theme(base).colors, base.colors);
                assert_eq!(base.colors.face, base.colors.menu);
            }
            p.set(Menu, 0xabcdef);
            p.set(Face, 0x123456);
            let t = p.theme(crate::theme::theme(era));
            assert_eq!((t.colors.menu, t.colors.face), (rgb(0xabcdef), rgb(0x123456)));
            assert_eq!(p.theme(&crate::theme::WINXP).colors, crate::theme::WINXP.colors);
        }
    }
}
