//! The 7 and Vista styles above size 1: what an outside review of 2026-12-16 found when the 100%
//! layout is laid times the size (menus placed, lists fitted to the screen, letters and lines
//! within their room). All inputs are made up: no window, file or network of anyone's.

use bevel_core::bar_menu;
use bevel_core::fb::Rect;
use bevel_core::layout;
use bevel_core::paint::{Menu, MenuStyle};
use bevel_core::scale::Scale;
use bevel_core::seven::{Dpi, popup};
use bevel_core::start;
use bevel_core::text::{self, Fonts};
use bevel_core::theme::{BarStyle, Era, WIN2000};

fn fonts() -> Fonts<'static> {
    Fonts { regular: text::segoe(12, false), bold: text::segoe_bold(12) }
}

/// The Bevel95 submenu as the bar's menu opens it under `style`.
fn own_menu(style: BarStyle) -> Menu {
    let mut child = bar_menu::own_menu_in(bar_menu::Own::default(), style);
    child.seven_dpi = Some(Dpi::P100);
    child.vista = style == BarStyle::Vista;
    child
}

/// The bar's right-click menu opened at `at` on `screen`, then its Bevel95 submenu: the two
/// windows' rectangles as the platform makes them (the size times the 1x layout).
fn bar_menu_and_submenu(style: BarStyle, s: Scale, screen: Rect, at: (i32, i32)) -> (Rect, Rect) {
    let era = Era::Win2000;
    let seven = (style == BarStyle::Seven).then_some(bar_menu::Seven::default());
    let mut root = bar_menu::menu_in(era, false, false, seven);
    root.seven_dpi = Some(Dpi::P100);
    root.vista = style == BarStyle::Vista;
    let p = popup::layout(&root, Dpi::P100);
    let (pw, ph) = (s.len(p.width), s.len(p.height));
    let (px, py) = layout::place_popup(at.0, at.1, pw, ph, screen);
    let parent = Rect::new(px, py, pw, ph);
    let index = (0..root.entries.len())
        .find(|&i| bar_menu::entry_in(era, false, false, seven, i) == Some(bar_menu::BarEntry::Bevel95))
        .expect("the Bevel95 entry");
    let r = s.rect(p.rects[index]);
    let entry = Rect::new(px + r.x, py + r.y, r.w, r.h);
    let long = start::long_rule(era, start::LongKind::Other, false);
    let (c, x, y) =
        start::place_cascade(&WIN2000, &fonts(), era, &own_menu(style), MenuStyle::SevenPopup, long, 0, s, screen, parent, entry, false);
    (parent, Rect::new(x, y, s.len(c.width), s.len(c.height)))
}

/// Point 2 of the review: right-click the bar near the bottom right and open Bevel95. At every
/// size (quarter sizes too), under 7 and Vista, on a screen at 0,0 and on screens whose origin is
/// elsewhere, opened near either end and at the top: the submenu is wholly on the screen and
/// beside its parent (its border over the parent's at most) wherever one side has room.
#[test]
fn the_bevel95_submenu_stays_on_the_screen_beside_its_parent_at_every_size() {
    let screens = [Rect::new(0, 0, 1920, 1080), Rect::new(-1920, 0, 1920, 1080), Rect::new(2560, -360, 1920, 1080), Rect::new(0, 0, 1024, 768)];
    for style in [BarStyle::Seven, BarStyle::Vista] {
        for q in 4..=16 {
            let s = Scale::from_quarters(q);
            for screen in screens {
                for at in [(screen.right() - 210, screen.bottom() - 30), (screen.x + 10, screen.bottom() - 30), (screen.x + screen.w / 2, screen.y + 20)] {
                    let (parent, child) = bar_menu_and_submenu(style, s, screen, at);
                    let case = format!("{style:?} at {s} on {screen:?} from {at:?}: parent {parent:?} child {child:?}");
                    if child.h > screen.h || child.w > screen.w {
                        // (larger than the screen itself, e.g. 2.75 on 1024 x 768: no place fits it)
                        continue;
                    }
                    assert!(
                        child.x >= screen.x && child.right() <= screen.right() && child.y >= screen.y && child.bottom() <= screen.bottom(),
                        "{case}: off the screen"
                    );
                    // Beside its parent wherever one side has room (else, as every Windows menu,
                    // over it at the screen's edge).
                    let b = s.at(3);
                    let room = parent.right() - b + child.w <= screen.right() || parent.x + b - child.w >= screen.x;
                    let overlap = child.right().min(parent.right()) - child.x.max(parent.x);
                    assert!(!room || overlap <= s.len(3), "{case}: over its parent by {overlap}");
                }
            }
        }
    }
    // The review's case exactly: 7 at 2 on 1920 x 1080, near the bottom right: was 786..1374.
    let (parent, child) = bar_menu_and_submenu(BarStyle::Seven, Scale::whole(2), Rect::new(0, 0, 1920, 1080), (1710, 1050));
    assert!(child.bottom() <= 1080 && child.right() <= parent.x + Scale::whole(2).len(3), "{parent:?} {child:?}");
}
