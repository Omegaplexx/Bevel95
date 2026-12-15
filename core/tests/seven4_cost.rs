//! What the 7 bar's glass costs on a 2560-pixel-wide screen, before 2026-12-15 and now (ignored:
//! timings, run by hand with `cargo test --release -p bevel-core --test seven4_cost -- --ignored
//! --nocapture`). Before: at size 2 Windows 7's own 200% bar (72 rows) blurred at the screen's own
//! pixels; at size 4 the 200% bar's glass, the screen reduced to its pixels (1280 x 72), blurred
//! there and the whole bar enlarged 2x. Now: the 100% bar's glass (640 x 40), the screen reduced to
//! the 100% bar's pixels by the size, blurred there; then the bar drawn from the masters at the size
//! (`seven4::bar::upscale`: the glass enlarged smoothly, the parts laid over it), and for comparison
//! the 1x picture enlarged exactly.

use bevel_core::fb::Framebuffer;
use bevel_core::paint::{self, Bar};
use bevel_core::scale::Scale;
use bevel_core::seven::glass;
use bevel_core::text::Fonts;
use std::time::Instant;

fn backdrop(w: i32, h: i32) -> Framebuffer {
    let mut f = Framebuffer::new(w, h, 0);
    for (i, p) in f.pixels.iter_mut().enumerate() {
        *p = 0xFF00_0000 | ((i as u32).wrapping_mul(2_654_435_761) & 0x00FF_FFFF);
    }
    f
}

/// The median of `n` runs of `f`, in microseconds.
fn median(n: usize, mut f: impl FnMut()) -> u128 {
    let mut t: Vec<u128> = (0..n)
        .map(|_| {
            let s = Instant::now();
            f();
            s.elapsed().as_micros()
        })
        .collect();
    t.sort();
    t[n / 2]
}

#[test]
#[ignore = "timings, by hand"]
fn the_glass_before_and_after() {
    let sky = glass::Colorization::default();
    let screen_w = 2560;
    let theme = &bevel_core::theme::WIN7;
    let font = bevel_core::text::stored("Tahoma", 11, false).unwrap();
    let fonts = Fonts { regular: &font, bold: &font };
    // Before, size 2: the 200% bar, 72 rows, blurred at the screen's pixels.
    let around = backdrop(screen_w + 2 * glass::REACH_X, 72 + 2 * glass::REACH_Y);
    let before2 = median(21, || {
        std::hint::black_box(glass::glass(&around, glass::REACH_X, glass::REACH_Y, screen_w, 72, &sky));
    });
    // Before, size 4: the 200% bar's glass reduced by 2 and the bar enlarged 2x.
    let f2 = Scale::whole(2);
    let (rx, ry) = glass::reach_on_screen(f2);
    let around4 = backdrop(screen_w + 2 * rx, 144 + 2 * ry);
    let small72 = Framebuffer::new(1280, 72, 0xFF20_4060);
    let before4 = median(21, || {
        std::hint::black_box(glass::glass_enlarged(&around4, (rx, ry), 1280, 72, f2, &sky));
        std::hint::black_box(f2.enlarge(&small72));
    });
    println!("before: size 2 glass at the screen's pixels {before2} us; size 4 glass reduced to 200% and the bar enlarged 2x {before4} us");
    for q in [8, 16] {
        let s = Scale::from_quarters(q);
        let (rx, ry) = glass::reach_on_screen(s);
        let h = s.len(40);
        let around = backdrop(screen_w + 2 * rx, h + 2 * ry);
        let w1 = s.old_cover(screen_w);
        let glass_us = median(21, || {
            std::hint::black_box(glass::glass_enlarged(&around, (rx, ry), w1, 40, s, &sky));
        });
        let g = glass::glass_enlarged(&around, (rx, ry), w1, 40, s, &sky);
        let bar = Bar { clock: "3:45 PM".into(), date: "12/15/2026".into(), tray: vec![None, None], seven_glass: Some(g), ..Bar::default() };
        let mut fb = Framebuffer::new(w1, 40, 0);
        let (_, rec) = bevel_core::seven4::bar::record(|| paint::paint_bar(&mut fb, theme, &fonts, &bar));
        let rec = rec.unwrap();
        // (the first draw makes and keeps the parts; the timings are of a paint after it)
        let _ = bevel_core::seven4::bar::upscale(&rec, s, bevel_core::seven4::bar::Letters::Smooth);
        let draw_us = median(21, || {
            std::hint::black_box(bevel_core::seven4::bar::upscale(&rec, s, bevel_core::seven4::bar::Letters::Smooth));
        });
        let exact_us = median(21, || {
            std::hint::black_box(s.enlarge(&fb));
        });
        println!(
            "now: size {}: glass reduced to the 100% bar ({w1} x 40) and blurred {glass_us} us; the bar drawn from the masters {draw_us} us (the 1x picture enlarged exactly {exact_us} us); parts kept {} bytes",
            s,
            bevel_core::seven4::bar::kept_bytes()
        );
    }
}
