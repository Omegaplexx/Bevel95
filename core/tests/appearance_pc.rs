//! Display Properties > Appearance as it opens (Windows Standard, Desktop) in the 95, 98 and 2000
//! looks, compared with each Reference PC's own page (`refs/vm/<pc>-truecolor-display-appearance.png`
//! in the private captures). Ignored: it needs those captures.
//!
//!     cargo test -p bevel-core --test appearance_pc -- --ignored --nocapture
//!
//! Compared: the page below the tabs (the tab row shows only the working pages). The pixels that
//! still differ (2026-12-21): the 9x sample's "Window Text" and "OK" letters, 2000's sample OK one
//! row high, Delete grayed for Windows' own schemes, and on 2000 the keyboard cues the capture shows
//! (focus dots, underlines). The counts may only fall.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

fn private() -> PathBuf {
    std::env::var_os("BEVEL95_PRIVATE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("private"))
}

/// A PNG as (width, height, 0xRRGGBB pixels).
fn read_png(path: &Path) -> (i32, i32, Vec<u32>) {
    let file = BufReader::new(File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let step = if info.color_type == png::ColorType::Rgba { 4 } else { 3 };
    let pixels = buf[..info.line_size * info.height as usize]
        .chunks(step)
        .map(|c| (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]))
        .collect();
    (info.width as i32, info.height as i32, pixels)
}

#[test]
#[ignore = "needs the Reference PCs' captures in the private folder"]
fn the_appearance_page_matches_each_reference_pc() {
    // (look, where the dialog sits in the capture, the most pixels that may differ)
    for (look, (ox, oy), most) in [("win95", (66, 66), 551), ("win98", (110, 110), 551), ("win2000", (0, 0), 715)] {
        let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden").join(format!("{look}-display-appearance.png"));
        let capture = private().join("reference").join("refs").join("vm").join(format!("{look}-truecolor-display-appearance.png"));
        let (gw, _, ours) = read_png(&golden);
        let (cw, _, theirs) = read_png(&capture);
        let mut differ = 0;
        for y in 51..404 {
            for x in 13..391 {
                if ours[(y * gw + x) as usize] != theirs[((y + oy) * cw + x + ox) as usize] {
                    differ += 1;
                }
            }
        }
        println!("{look}: {differ} of {} pixels of the page differ", 353 * 378);
        assert!(differ <= most, "{look}: {differ} pixels differ (at most {most})");
    }
}
