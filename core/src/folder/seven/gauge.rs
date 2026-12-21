//! Computer's capacity gauge at the final display size. A fill never
//! replaces the frame, even when the drive is completely full.
use crate::art::{Look, Pic, pic_exactly};
use crate::fb::Icon;
use std::sync::Arc;

const FILLS: Pic = pic_exactly::<7568>("seven/folder-gauges", Look::Win7);
const BLUE: usize = 123;
const RED: usize = 49;
const ROWS: usize = 11;
const FULL: usize = 65536;

pub(super) fn fraction(space: crate::folder::Space) -> usize {
    let used = space.capacity.saturating_sub(space.free);
    (u128::from(used) * FULL as u128 / u128::from(space.capacity.max(1))) as usize
}

/// The regular and low-space bands have different horizontal profiles.
/// Keep the six lighter and five darker scanlines separate at the shine.
fn color(tex: &[u8], stride: usize, x: f32, y: f32) -> u32 {
    let read = |x: usize, y: usize| {
        let i = (stride * y + x) * 4;
        let [r, g, b, a]: [u8; 4] = tex[i..i + 4].try_into().unwrap();
        // The four transparent corners meet the white well.
        let back = 255 - a;
        u32::from_be_bytes([255, r + back, g + back, b + back])
    };
    let x = (x * stride as f32 - 0.5).clamp(0.0, (stride - 1) as f32);
    let y = if y < 6.0 { (y - 0.5).clamp(0.0, 5.0) } else { (y - 0.5).clamp(6.0, 10.0) };
    let (i, j) = (x as usize, y as usize);
    let row = |k| crate::aero_motion::mix(read(i, k), read((i + 1).min(stride - 1), k), (x.fract() * 256.0) as u32);
    crate::aero_motion::mix(row(j), row((j + 1).min(ROWS - 1)), (y.fract() * 256.0) as u32)
}

pub(super) fn picture(used: usize, width: i32) -> Arc<Icon> {
    // Like the drive icons, keep recent sizes off the repeated paint path.
    use std::{cell::RefCell, collections::HashMap};
    type Cache = HashMap<(usize, i32), Arc<Icon>>;
    thread_local! { static CACHE: RefCell<Cache> = RefCell::new(Cache::new()); }
    CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        if cache.len() >= 16 && !cache.contains_key(&(used, width)) {
            cache.clear();
        }
        cache.entry((used, width)).or_insert_with(|| render(used, width)).clone()
    })
}

fn render(used: usize, width: i32) -> Arc<Icon> {
    let height = (13 * width + 94) / 189;
    let border = (width + 94) / 189;
    let inside = width - 2 * border;
    let fill = (inside as usize * used).div_ceil(FULL).min(inside as usize) as i32;
    let (tex, stride) = if used > FULL * 9 / 10 {
        (&FILLS.bytes()[4 * BLUE * ROWS..], RED)
    } else {
        (FILLS.bytes(), BLUE)
    };
    let mut pixels = Vec::with_capacity((height * width) as usize);
    let radius = width as f32 * 1.85 / 189.0;
    for y in 0..height {
        let dy = y.min(height - 1 - y);
        let edge = crate::aero_motion::mix(0xffb2b2b2, 0xff8c8c8c, (y * 256 / (height - 1)) as u32);
        let v = (y - border) as f32 + 0.5;
        let row = v * ROWS as f32 / (height - 2 * border) as f32;
        let well = if row < 1.0 { 0xfff2f2f2 } else if row >= 10.0 { 0xffe1e1e1 } else { 0xfffbfbfb };
        for x in 0..width {
            let dx = x.min(width - 1 - x);
            let inner = if x >= border && x < border + fill {
                color(tex, stride, ((x - border) as f32 + 0.5) / fill as f32, row)
            } else {
                well
            };
            if (dx.max(dy) as f32) >= radius {
                pixels.push(if dx.min(dy) < border { edge } else { inner });
                continue;
            }
            // Analytic rounded ends, with coverage evaluated only near corners.
            let x = radius - dx as f32 - 0.5;
            let y = radius - dy as f32 - 0.5;
            let d = radius + 0.5 - (x * x + y * y).sqrt();
            let a = (255.0 * d.clamp(0.0, 1.0)).round() as u32;
            let ink = crate::aero_motion::mix(edge, inner, (256.0 * (d - border as f32).clamp(0.0, 1.0)) as u32);
            pixels.push((a << 24) | (ink & 0xffffff));
        }
    }
    Arc::new(Icon { width, height, pixels })
}

#[test]
fn the_fill_stays_inside_both_ends_even_at_capacity() {
    for q in 5..=16 {
        let width = crate::scale::Scale::from_quarters(q).len(189);
        let empty = picture(0, width);
        for used in [1, FULL / 3, FULL - 1, FULL] {
            let bar = picture(used, width);
            for row in 0..bar.height {
                for x in [0, width - 1] {
                    let i = (row * width + x) as usize;
                    assert_eq!(bar.pixels[i], empty.pixels[i]);
                }
            }
            let i = (bar.height / 2 * width + width / 4) as usize;
            if used > FULL / 4 {
                let [_, r, _, b] = bar.pixels[i].to_be_bytes();
                assert_eq!(r > b, used > FULL * 9 / 10);
            }
        }
    }
}
