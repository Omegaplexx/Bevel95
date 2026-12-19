//! The round corners of Bevel95's windows in Windows 7's and Vista's frame above size 1 drawn sharp
//! (2026-12-17, the person's enlarged top-right corner under Vista and 7 Basic: "a staircase", a light
//! blue frame whose dark outline turned the corner in hard steps). Until then the corner's pixels were
//! the caption's master laid over the glass colour (Basic, Vista) or the 1x frame enlarged (Aero), and
//! the window was cut by a hard region that followed the 1x cut rows (`kit::smooth_cuts`), so the
//! outline and the cut disagreed and nothing behind the window showed through the edge.
//!
//! Now each corner pixel is the frame's master sampled at the final size (`aero_controls::
//! sharp_frame`): its colour over black and its own share, the soft edge partly see-through. The
//! host lays them into the enlarged picture before the parts are laid again from their masters (so the
//! caption's X and its glow are laid over the master's corner, not over its 1x pixels enlarged:
//! `luna::lay_masters_over`), and shows the window as a layered window with each pixel's share
//! (`UpdateLayeredWindow`): what is behind the window shows through outside the round, blended on its
//! edge. Size 1 and `seven_drawn` / `vista_drawn = exact` keep the region as before.
//!
//! The same day (the person: "Seems like a weird thing to mix after all of that work"): under Aero
//! the WHOLE frame comes from the master, not only its corners (`seven4::frame::kit_frame`): its
//! sides, bottom, outer and inner lines, the caption's glass, glow and band, and the title's glow at
//! the final size; under Basic and Vista every part already was (caption, sides, bottom, X), and the
//! window's last screen column and row between whole sizes, past the parts, are the parts' own last
//! column and row. No pixel of the frame is the 1x frame enlarged.

use crate::aero_controls::{self, FrameNote, Glass};
use crate::fb::{Framebuffer, Rect};
use crate::scale::Scale;

/// One frame pixel: (x, y) in the picture's final pixels, what lies there under the parts laid again
/// from their masters, over black (0xFF alpha byte; black under Basic's caption, which is itself such
/// a part), and the pixel's share of 255.
pub type Pixel = (i32, i32, u32, u8);

/// The frame pixels the masters give of a window `w` x `h` (1x) in `glass`'s frame at `scale`, its
/// top-left at `origin` (1x) in a picture `total` 1x pixels large (the window lower and further in
/// while an open list reaches past it); `note` what its frame noted while painted (Aero's title:
/// `aero_controls::take_frame_note`). None at size 1.
pub fn of(glass: &Glass, w: i32, h: i32, scale: Scale, origin: (i32, i32), total: (i32, i32), note: Option<&FrameNote>) -> Vec<Pixel> {
    // (the window's right and bottom end: the picture's last pixel where the window reaches it)
    let end = |o: i32, n: i32, all: i32| if o + n >= all { scale.len(all) } else { scale.at(o + n) };
    let ends = (end(origin.0, w, total.0), end(origin.1, h, total.1));
    aero_controls::sharp_frame(glass, w, h, scale, origin, ends, note)
}

/// Lays `corners` into `big` (what lies under the parts there) and gives them as the pixels known
/// under the parts laid after (`luna::lay_masters_over`).
pub fn lay(big: &mut Framebuffer, corners: &[Pixel]) -> crate::luna::Known {
    let mut known = crate::luna::Known::with_capacity(corners.len());
    for &(x, y, c, _) in corners {
        if x >= 0 && y >= 0 && x < big.width && y < big.height {
            big.set(x, y, c);
            known.insert((x, y), c);
        }
    }
    known
}

/// Each pixel's share of a picture `width` x `height` shown as a layered window: opaque within the
/// rectangles `shown` (the window, an open list reaching past it), see-through everywhere else, the
/// corners' own shares where they are.
pub fn shares(width: i32, height: i32, shown: &[Rect], corners: &[Pixel]) -> Vec<u8> {
    let mut out = vec![0u8; (width.max(0) * height.max(0)) as usize];
    for r in shown {
        for y in r.y.max(0)..r.bottom().min(height) {
            let row = (y * width) as usize;
            out[row + r.x.max(0) as usize..row + r.right().min(width).max(r.x.max(0)) as usize].fill(255);
        }
    }
    for &(x, y, _, share) in corners {
        if x >= 0 && y >= 0 && x < width && y < height {
            out[(y * width + x) as usize] = share;
        }
    }
    out
}

/// The picture over black (`big`, its colours already times their share) with its shares, laid over
/// one colour `behind`: what the screen shows over a plain backdrop (the golden pictures).
pub fn over(big: &Framebuffer, shares: &[u8], behind: u32) -> Framebuffer {
    let mut out = big.clone();
    for (p, &a) in out.pixels.iter_mut().zip(shares) {
        let a = u32::from(a);
        let ch = |s: u32| (((*p >> s) & 255).min(a) + ((behind >> s) & 255) * (255 - a) / 255).min(255) << s;
        *p = 0xFF00_0000 | ch(16) | ch(8) | ch(0);
    }
    out
}

/// A kit window `size` (1x) in `glass`'s frame drawn at `scale` from the masters as the kit's host
/// draws it (`kit_letters::sharp`, and the corners from the frame's master): the picture over black
/// and each pixel's share. At size 1 the 1x picture, opaque. For the tests and golden pictures (the
/// host does the same in `bevel_winkit`'s `kit/paint.rs`).
pub fn sharp(size: (i32, i32), scale: Scale, letters: bool, glass: &Glass, paint: impl FnOnce(&mut Framebuffer)) -> (Framebuffer, Vec<u8>) {
    if scale.quarters() <= 4 {
        let one = crate::kit_letters::sharp(size, scale, letters, paint);
        let n = one.pixels.len();
        return (one, vec![255; n]);
    }
    let mut one = Framebuffer::new(size.0, size.1, 0xFF00_0000);
    aero_controls::take_frame_note();
    let ((((), ops), lines), covers) = crate::kit_letters::covered(true, || {
        crate::kit_letters::record(letters, || crate::luna_masters::parts(true, || paint(&mut one)))
    });
    let note = aero_controls::take_frame_note();
    let mut big = scale.enlarge(&one);
    let corners = of(glass, size.0, size.1, scale, (0, 0), size, note.as_ref());
    // (the frame is laid under every cover: an open list lies over it)
    let mut known = Default::default();
    crate::kit_letters::kept_under(&mut big, &covers, scale, size, |big| known = lay(big, &corners));
    crate::kit_letters::lay_masters_covered(&mut big, &one, &ops, &covers, scale, false, Some(&known));
    crate::kit_letters::lay_covered(&mut big, &lines, &covers, scale, size);
    let shares = shares(big.width, big.height, &[Rect::new(0, 0, big.width, big.height)], &corners);
    (big, shares)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::Form;
    use crate::text::Fonts;

    const SIZES: [i32; 5] = [5, 6, 7, 8, 12];

    fn fonts() -> Fonts<'static> {
        Fonts { regular: crate::text::tahoma_cleartype(false), bold: crate::text::tahoma_cleartype(true) }
    }

    /// The three dresses: (name, Basic, Vista).
    const DRESSES: [(&str, bool, bool); 3] = [("7 Aero", false, false), ("7 Basic", true, false), ("Vista", true, true)];

    /// Run in the dress's frame (one of Bevel95's kit windows, `seven::framed`), drawn as the host
    /// draws it at `quarters`: the picture over black, its shares, its 1x size, its glass, its 1x
    /// painting (its letters noted, as the host paints it).
    fn run_window(basic: bool, vista: bool, active: bool, quarters: i32) -> (Framebuffer, Vec<u8>, (i32, i32), Glass, Framebuffer) {
        use crate::dialog::{Dialog, DialogWindow};
        use crate::seven::framed::SevenFramed;
        aero_controls::set_upscaled(true);
        aero_controls::set_vista_upscaled(true);
        let f = fonts();
        let glass = |w: i32, h: i32| Glass { glass: Framebuffer::new(w, h, 0xFF6F_8DB4), at: (100, 100), screen: (1920, 1080), basic, active, vista };
        let mut w = SevenFramed::new(DialogWindow::new(Dialog::new_seven_run(), vec!["notepad".into()]), Some(glass(1, 1)));
        w.layout(&f);
        w.set_active(active);
        let size = w.size();
        let g = w.frame_glass().cloned().expect("the frame's glass");
        let theme = if vista { &crate::theme::VISTA_DIALOGS } else { &crate::theme::WIN7_DIALOGS };
        let (big, shares) = sharp(size, Scale::from_quarters(quarters), true, &g, |one| aero_controls::dressed(vista, || w.paint(one, theme, &f)));
        let mut one = Framebuffer::new(size.0, size.1, 0xFF00_0000);
        crate::kit_letters::record(true, || aero_controls::dressed(vista, || w.paint(&mut one, theme, &f)));
        (big, shares, size, g, one)
    }

    /// The largest difference of two pixels' channels.
    fn off(a: u32, b: u32) -> u32 {
        [16, 8, 0].iter().map(|sh| ((a >> sh) & 255).abs_diff((b >> sh) & 255)).max().unwrap()
    }

    /// Every frame pixel of Run (`w` x `h`) in the dress's frame at `s` as its masters give it, over
    /// black, with its share (`aero_controls::sharp_frame`: under Aero DWM's frame field,
    /// `seven4::frame::kit_frame`, checked against an area sampler of its own in its tests; under Basic
    /// and Vista the four parts' masters on the window's 1x plan, checked against each part's master
    /// sampled on its own in `aero_controls`' tests), paler behind, the title's glow at the final size.
    fn masters_frame(glass: &Glass, w: i32, h: i32, s: Scale) -> std::collections::HashMap<(i32, i32), (u32, u8)> {
        let note = FrameNote { client_top: aero_controls::TOP, title: "Run".into(), at: (8, 7), color: aero_controls::TEXT, aero: true, letters: true };
        let note = (!glass.basic).then_some(&note);
        aero_controls::sharp_frame(glass, w, h, s, (0, 0), (s.len(w), s.len(h)), note).into_iter().map(|(x, y, c, a)| ((x, y), (c, a))).collect()
    }

    /// The final pixels whose look the frame's masters do not give: the caption's X (Aero's, its button
    /// and the glow round it while hot; Basic's and Vista's are laid from their masters as parts, as
    /// before) and the title's letters (drawn after at the final size: `kit_letters`), 1x rectangles
    /// times the size.
    fn not_the_frame_s(basic: bool, vista: bool, w: i32, s: Scale) -> [Rect; 2] {
        let close = if vista {
            Rect::new(w - 38, 10, 28, 15)
        } else if basic {
            Rect::new(w - 41, 10, 31, 17)
        } else {
            Rect::new(w - 55 - 1, 0, 49 + 2, 22)
        };
        let title = if basic { Rect::new(10, 9, 24, 15) } else { Rect::new(6, 6, 24, 16) };
        [s.rect(close), s.rect(title)]
    }

    /// For each dress, in front and not, at each of the five sizes, every pixel of Run's frame outside
    /// the client is its masters' (`masters_frame`), its share included: the round corners, the
    /// sides, the bottom, the outer and inner lines, the caption (under Aero its glass and glow); the X
    /// and the title's letters aside. Outside the round the window is see-through, on its edge partly,
    /// and nothing else is see-through.
    #[test]
    fn the_whole_frame_is_the_master_s_at_every_size() {
        for (name, basic, vista) in DRESSES {
            for active in [true, false] {
                for q in SIZES {
                    let s = Scale::from_quarters(q);
                    let (big, shares, (w, h), glass, _) = run_window(basic, vista, active, q);
                    let want = masters_frame(&glass, w, h, s);
                    let client = s.rect(glass.client(w, h));
                    let aside = not_the_frame_s(basic, vista, w, s);
                    let mut checked = 0;
                    for y in 0..big.height {
                        for x in 0..big.width {
                            if client.contains(x, y) {
                                continue;
                            }
                            let i = (y * big.width + x) as usize;
                            let Some(&(c, share)) = want.get(&(x, y)) else {
                                panic!("{name} active {active} q {q} ({x}, {y}): a frame pixel the masters do not give");
                            };
                            assert_eq!(shares[i], share, "{name} active {active} q {q} ({x}, {y}): the share");
                            if share == 0 || aside.iter().any(|r| r.contains(x, y)) {
                                continue;
                            }
                            let got = big.pixels[i] | 0xFF00_0000;
                            assert!(off(got, c) <= 1, "{name} active {active} q {q} ({x}, {y}): {got:08X}, the master's {c:08X}");
                            checked += 1;
                        }
                    }
                    assert!(checked > 1000, "{name} q {q}: {checked}");
                    assert!(want.values().any(|p| p.1 == 0) && want.values().any(|p| p.1 > 0 && p.1 < 255), "{name} q {q}: a round with a soft edge");
                    let see_through = shares.iter().filter(|&&a| a < 255).count();
                    assert_eq!(see_through, want.values().filter(|p| p.1 < 255).count(), "{name} q {q}");
                }
            }
        }
    }

    /// No pixel of the frame is the 1x frame enlarged where its masters give another (the person, of
    /// a frame whose corners alone were the master's: "Seems like a weird thing to mix after all of
    /// that work"): every frame pixel that equals the 1x picture enlarged is one the masters give so
    /// too; and between whole sizes each side's band (left, right, bottom and the caption) has soft
    /// pixels the 1x frame enlarged has not (its lines a fraction of a pixel wide on the screen).
    #[test]
    fn no_frame_pixel_is_the_one_x_frame_enlarged() {
        for (name, basic, vista) in DRESSES {
            for q in SIZES {
                let s = Scale::from_quarters(q);
                let (big, shares, (w, h), glass, one) = run_window(basic, vista, true, q);
                let enlarged = s.enlarge(&one);
                let want = masters_frame(&glass, w, h, s);
                let client = s.rect(glass.client(w, h));
                let aside = not_the_frame_s(basic, vista, w, s);
                let mut soft = [0; 4];
                for (&(x, y), &(c, share)) in &want {
                    if share < 255 || client.contains(x, y) || aside.iter().any(|r| r.contains(x, y)) || x >= big.width || y >= big.height {
                        continue;
                    }
                    let got = big.get(x, y) | 0xFF00_0000;
                    let old = enlarged.get(x, y) | 0xFF00_0000;
                    assert!(got != old || off(c, old) <= 1, "{name} q {q} ({x}, {y}): {got:08X} is the 1x frame enlarged, the master's {c:08X}");
                    if off(got, old) >= 4 {
                        let band = if y < client.y {
                            3
                        } else if y >= client.bottom() {
                            2
                        } else if x < client.x {
                            0
                        } else {
                            1
                        };
                        soft[band] += 1;
                    }
                }
                let _ = shares;
                if !s.is_whole() {
                    assert!(soft.iter().all(|&n| n > 0), "{name} q {q}: soft pixels by band (left, right, bottom, caption) {soft:?}");
                }
            }
        }
    }

    /// The sides join the corners with no seam: across the edge of each corner square (Aero: 24 1x
    /// pixels from the window's edge, where the field's corner slice meets its stretched middle; Basic
    /// and Vista: the caption's top slice and its middle), the outermost eight 1x pixels of the side
    /// go on as they came (no step larger than the one before it, plus 2 levels), down the sides and
    /// across the top and bottom.
    #[test]
    fn the_sides_join_the_corners_without_a_seam() {
        for (name, basic, vista) in DRESSES {
            for q in SIZES {
                let s = Scale::from_quarters(q);
                let (big, shares, (w, h), glass, one) = run_window(basic, vista, true, q);
                let aside = not_the_frame_s(basic, vista, w, s);
                let at = |x: i32, y: i32| big.get(x, y) | 0xFF00_0000;
                let opaque = |x: i32, y: i32| shares[(y * big.width + x) as usize] == 255;
                let (fw, fh) = (s.at(w), s.at(h));
                let band = s.at(8);
                // (the rows where a corner square ends, down each side; the columns, across the top
                // and the bottom)
                let rows: Vec<i32> = if basic { vec![s.at(9)] } else { vec![s.at(24), fh - s.at(24)] };
                let cols: Vec<i32> = if basic { vec![] } else { vec![s.at(24), fw - s.at(24)] };
                let mut seen = 0;
                for &b in &rows {
                    for x in (0..band).chain(fw - band..fw) {
                        if !(opaque(x, b - 2) && opaque(x, b - 1) && opaque(x, b)) || aside.iter().any(|r| r.contains(x, b)) {
                            continue;
                        }
                        let (before, step) = (off(at(x, b - 1), at(x, b - 2)), off(at(x, b), at(x, b - 1)));
                        assert!(step <= before + 2, "{name} q {q} column {x}, rows {}..{b}: a seam ({before} then {step})", b - 2);
                        seen += 1;
                    }
                }
                if basic {
                    // Basic's caption meets its sides where Windows' own pictures meet (a step of
                    // their own there at 1x): no larger step than the 1x pictures' own, plus 2.
                    let (b, b1) = (s.at(glass.top()), glass.top());
                    for x in (0..band).chain(fw - band..fw) {
                        // (the 1x columns the final column covers, from the window's nearer end)
                        let (c0, c1) = if 2 * x < fw { ((4 * x) / q, (4 * (x + 1) - 1) / q) } else { (w - (4 * (fw - x) + q - 1) / q, w - 1 - (4 * (fw - x - 1)) / q) };
                        let own = (c0..=c1.min(w - 1)).map(|x1| off(one.get(x1, b1) | 0xFF00_0000, one.get(x1, b1 - 1) | 0xFF00_0000)).max().unwrap_or(0);
                        let step = off(at(x, b), at(x, b - 1));
                        assert!(step <= own + 2, "{name} q {q} column {x}: the caption meets the side with a step {step}, Windows' own {own}");
                        seen += 1;
                    }
                }
                for &b in &cols {
                    for y in (0..band).chain(fh - band..fh) {
                        if !(opaque(b - 2, y) && opaque(b - 1, y) && opaque(b, y)) || aside.iter().any(|r| r.contains(b, y)) {
                            continue;
                        }
                        let (before, step) = (off(at(b - 1, y), at(b - 2, y)), off(at(b, y), at(b - 1, y)));
                        assert!(step <= before + 2, "{name} q {q} row {y}, columns {}..{b}: a seam ({before} then {step})", b - 2);
                        seen += 1;
                    }
                }
                assert!(seen > 10, "{name} q {q}: {seen}");
            }
        }
    }

    /// The first column of each row (and the first row of each column) that is at least half covered,
    /// round each corner of a picture `w` x `h` with shares `shares`, in rows (columns) from the corner.
    fn outlines(shares: &[u8], w: i32, h: i32, reach: i32) -> Vec<Vec<i32>> {
        let covered = |x: i32, y: i32| shares[(y * w + x) as usize] >= 128;
        let mut out = Vec::new();
        for (fx, fy) in [(false, false), (true, false), (false, true), (true, true)] {
            let at = |u: i32, v: i32| covered(if fx { w - 1 - u } else { u }, if fy { h - 1 - v } else { v });
            out.push((0..reach).map(|v| (0..reach).find(|&u| at(u, v)).unwrap_or(reach)).collect());
            out.push((0..reach).map(|u| (0..reach).find(|&v| at(u, v)).unwrap_or(reach)).collect());
        }
        out
    }

    /// No staircase: round every corner, in every dress and size, the outline never stays on one
    /// column for two rows and then jumps two or more (the 1x steps enlarged), down the rows or
    /// across the columns; and it is round (it reaches into the window more than one pixel).
    #[test]
    fn the_outline_is_round_without_steps() {
        for (name, basic, vista) in DRESSES {
            for q in SIZES {
                let (big, shares, ..) = run_window(basic, vista, true, q);
                let reach = Scale::from_quarters(q).len(12);
                let lines = outlines(&shares, big.width, big.height, reach);
                // (Basic's caption is round at its top corners only; its bottom corners are square.)
                for (k, line) in lines.iter().enumerate().filter(|(k, _)| !basic || *k < 4) {
                    assert!(line[0] > 1, "{name} q {q} outline {k}: {line:?} is not round");
                    for y in 1..line.len() - 1 {
                        let (a, b, c) = (line[y - 1], line[y], line[y + 1]);
                        assert!(!(a == b && b - c >= 2), "{name} q {q} outline {k} at {y}: a step ({a}, {b}, {c}) in {line:?}");
                    }
                }
            }
        }
    }

    /// The old way, for comparison: the 1x cut rows times the size by blocks make exactly such steps
    /// (the test above would fail on them).
    #[test]
    fn blocks_of_the_one_x_cut_would_be_steps() {
        let glass = Glass { glass: Framebuffer::new(1, 1, 0), at: (0, 0), screen: (1, 1), basic: true, active: true, vista: true };
        let (w, h) = (427, 264);
        let cuts = aero_controls::corner_cuts(&glass, w, h);
        let s = Scale::from_quarters(8);
        let (fw, fh) = (s.len(w), s.len(h));
        let mut shares = vec![255u8; (fw * fh) as usize];
        for &(v, x0, x1) in &cuts {
            for y in s.at(v)..s.at(v + 1) {
                for x in (0..s.at(x0)).chain(s.at(x1)..fw) {
                    shares[(y * fw + x) as usize] = 0;
                }
            }
        }
        let line = &outlines(&shares, fw, fh, s.len(12))[0];
        assert!((1..line.len() - 1).any(|y| line[y - 1] == line[y] && line[y] - line[y + 1] >= 2), "{line:?}");
    }

    /// Nothing at size 1: the host keeps its region there.
    #[test]
    fn nothing_at_size_one() {
        for (_, basic, vista) in DRESSES {
            let glass = Glass { glass: Framebuffer::new(400, 300, 0xFF6F_8DB4), at: (0, 0), screen: (1920, 1080), basic, active: true, vista };
            assert!(of(&glass, 400, 300, Scale::ONE, (0, 0), (400, 300), None).is_empty());
        }
    }

    /// The shares: opaque inside what is shown, see-through elsewhere, the corners' own.
    #[test]
    fn shares_are_the_window_its_list_and_its_corners() {
        let s = shares(10, 6, &[Rect::new(0, 0, 6, 6), Rect::new(6, 4, 4, 2)], &[(0, 0, 0xFF00_0000, 0), (1, 0, 0xFF10_1010, 77)]);
        assert_eq!(&s[0..10], &[0, 77, 255, 255, 255, 255, 0, 0, 0, 0]);
        assert_eq!(&s[40..50], &[255; 10]);
        let over_white = over(&Framebuffer::new(10, 6, 0xFF10_1010), &s, 0xFFFF_FFFF);
        assert_eq!(over_white.get(0, 0), 0xFFFF_FFFF);
        assert_eq!(over_white.get(9, 0), 0xFFFF_FFFF);
        assert_eq!(over_white.get(3, 3), 0xFF10_1010);
    }
}
