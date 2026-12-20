//! The Windows 7 folder dress. Hand-made paths and item records only.
use bevel_core::aero_controls::Glass;
use bevel_core::desktop_icons::{Item, Picture};
use bevel_core::fb::{Framebuffer, Icon, Rect};
use bevel_core::folder::{
    FolderWindow, History, Part, Place, Tool,
    seven::{self, Destination, Hit},
};
use bevel_core::kit::{Form, Key, Mods};
use bevel_core::kit_corners;
use bevel_core::scale::Scale;
use bevel_core::text::{Fonts, segoe};
use bevel_core::theme::{Era, WIN7_DIALOGS};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

fn read_png(path: &Path) -> Framebuffer {
    let file = BufReader::new(File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let step = if info.color_type == png::ColorType::Rgba { 4 } else { 3 };
    let pixels = buf[..info.line_size * info.height as usize]
        .chunks(step)
        .map(|c| u32::from_be_bytes([c.get(3).copied().unwrap_or(255), c[0], c[1], c[2]]))
        .collect();
    Framebuffer { width: info.width as i32, height: info.height as i32, pixels }
}

fn write_png(path: &Path, fb: &Framebuffer) {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, fb.width as u32, fb.height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let data: Vec<u8> = fb.pixels.iter().flat_map(|&p| p.rotate_left(8).to_be_bytes()).collect();
    writer.write_image_data(&data).unwrap();
    writer.finish().unwrap();
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

const DIRECTORY: &str = r"D:\Home\Projects";
fn fonts() -> Fonts<'static> {
    Fonts { regular: segoe(12, false), bold: segoe(12, true) }
}
fn folder(basic: bool) -> FolderWindow {
    let mut glass = Framebuffer::new(800, 320, 0xffb9d1ea);
    for y in 0..320 {
        for x in 0..800 {
            let a = ((x + y) / 13) as u32;
            glass.set(x, y, 0xff5090bd + a * 0x00010100);
        }
    }
    let pic = Icon { width: 16, height: 16, pixels: vec![0; 256] };
    let mut f = FolderWindow::new(Era::Win2000, "Projects", pic.clone(), true, (800, 320));
    f.set_seven(
        Some(Glass { glass, at: (122, 74), screen: (1024, 768), basic, vista: false, active: true }),
        Place::Folder(DIRECTORY.into()),
    );
    f.show_place("Projects", pic.clone(), true, DIRECTORY, pic);
    f.apply_view_state(&f.view_state());
    f.set_history_ends(true, true);
    f.layout(&fonts());
    f.set_items(sample());
    f
}
fn sample() -> Vec<Item> {
    [
        ("Archive", true, "File folder"),
        ("Drawings", true, "File folder"),
        ("Autumn.jpg", false, "JPEG image"),
        ("Notes.txt", false, "Text Document"),
        ("Schedule.txt", false, "Text Document"),
    ]
    .into_iter()
    .map(|(name, folder, kind)| Item {
        id: format!(r"{DIRECTORY}\{name}"),
        name: name.into(),
        picture: if folder { Picture::Folder } else { Picture::Own(None) },
        folder,
        shortcut: false,
        type_name: kind.into(),
        size: 12345,
        modified: 133_180_704_000_000_000,
    })
    .collect()
}

fn paint(f: &FolderWindow, q: i32) -> Framebuffer {
    let scale = Scale::from_quarters(q);
    let (mut out, mut share) =
        kit_corners::sharp(f.size(), scale, true, f.frame_glass().unwrap(), |fb| f.paint(fb, &WIN7_DIALOGS, &fonts()));
    // Use the window's own region at 1x and the layered frame's alpha above
    // it. A solid test backdrop would otherwise be baked into the four tips.
    if q == 4 {
        for (y, left, right) in f.cut_rows() {
            for x in (0..left).chain(right..out.width) {
                share[(y * out.width + x) as usize] = 0;
            }
        }
    }
    for (p, a) in out.pixels.iter_mut().zip(share) {
        let a = u32::from(a);
        let straight = |c: u32| ((c * 255 + a / 2) / a.max(1)).min(255);
        *p = match a {
            0 => 0,
            255 => *p | 0xff00_0000,
            _ => a << 24 | straight((*p >> 16) & 255) << 16 | straight((*p >> 8) & 255) << 8 | straight(*p & 255),
        };
    }
    out
}
fn scenes(write: bool) {
    for basic in [true, false] {
        let f = folder(basic);
        for q in [4, 6, 8] {
            let name = format!("win7-folder-{}-{}.png", if basic { "basic" } else { "aero" }, 25 * q);
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(&name);
            let fb = paint(&f, q);
            if write {
                write_png(&path, &fb);
            } else {
                let expected = read_png(&path);
                assert_eq!((fb.width, fb.height), (expected.width, expected.height));
                let diff = fb.pixels.iter().zip(expected.pixels).filter(|(a, b)| **a != *b).count();
                assert_eq!(diff, 0, "{name}");
            }
        }
    }
}
#[test]
#[ignore = "writes only the six Windows 7 Explorer golden pictures"]
fn write_seven_folders() {
    scenes(true);
}
#[test]
fn seven_folder_goldens() {
    scenes(false);
}

#[test]
fn window_geometry_tracks_maximize_restore_and_inactive() {
    for basic in [true, false] {
        let mut f = folder(basic);
        assert_eq!(f.rect(Part::Tool(Tool::Back)), Some(Rect::new(10, 32, 27, 27)));
        assert_eq!(f.hit(49, 46), Some(Part::Tool(Tool::Forward)));
        assert_eq!(f.hit(774, 13), Some(Part::Close));
        assert_eq!(f.hit(40, 13), None);
        assert!(f.hit(200, 165) == Some(Part::List));
        f.set_active(false);
        assert!(!f.frame_glass().unwrap().active);
        let inactive = paint(&f, 4);
        f.set_active(true);
        assert_ne!(inactive.get(330, 12), paint(&f, 4).get(330, 12));
        f.resize((1024, 728), true);
        assert!(f.frame_glass().is_none() && f.cut_rows().is_empty());
        assert_eq!(f.hit(12, 35), Some(Part::Tool(Tool::Back)));
        assert_eq!(f.hit(1010, 9), Some(Part::Close));
        // The first paint after a larger resize can precede the glass worker.
        f.resize((1080, 780), false);
        let _ = paint(&f, 4);
        f.resize(seven::MIN, false);
        let _ = paint(&f, 4);
        assert_eq!(f.hit(20, 47), Some(Part::Tool(Tool::Back)));
    }
}

#[test]
fn aero_caption_keeps_the_marks_in_place_as_the_face_changes() {
    let base = paint(&folder(false), 4);
    // The two marks are each 12 columns wide on the Aero reference PC.
    for (part, x, y) in [(Part::Minimize, 699, 10), (Part::Maximize, 726, 5)] {
        let mut f = folder(false);
        let r = f.rect(part).unwrap();
        f.hover(r.x + 10, r.y + 8);
        let hot = paint(&f, 4);
        f.set_pressed(Some(part));
        let pressed = paint(&f, 4);
        for frame in [&base, &hot, &pressed] {
            for i in x + 1..x + 11 {
                assert_eq!(frame.get(i, y), 0xff535666);
            }
            for i in [x, x + 11] {
                assert_eq!(frame.get(i, y + 1), 0xff535666);
            }
        }
        // Even at the join the red button's opaque upper edge stays white.
        assert_eq!(hot.get(746, 1), base.get(746, 1));
        assert_ne!(hot.get(r.x + 5, 7), base.get(r.x + 5, 7));
        assert_ne!(pressed.get(r.x + 5, 7), hot.get(r.x + 5, 7));
    }
    // The face meets Maximize on the first column, with no white inset.
    let join = base.get(745, 6);
    assert!((join >> 16 & 255) > (join & 255));
}

#[test]
fn navigation_preserves_the_translucent_rim_and_recess_at_100_percent() {
    let frame = paint(&folder(true), 4);
    // Basic reference with both directions enabled. The rim of Back and
    // the glass between the buttons use ExplorerFrame's straight alpha.
    for (x, y, rgb) in [(23, 34, 0x4766a1u32), (37, 37, 0xa6bcd2), (37, 46, 0xaec5db), (37, 56, 0xc6d9ed)] {
        let actual = frame.get(x, y);
        for (a, b) in actual.to_le_bytes()[..3].iter().zip(rgb.to_le_bytes()) {
            assert!(a.abs_diff(b) <= 2, "at {x},{y} got {actual:08x}");
        }
    }
}

#[test]
fn address_and_search_keep_the_three_bevel_bands_and_the_gap() {
    let f = folder(true);
    let small = paint(&f, 4);
    let double = paint(&f, 8);
    // Basic at 800 px wide, halfway down the straight sides.
    for (x, rgb) in [(542, 0x6e747b), (543, 0xd7e5f3), (548, 0xd7e5f3), (549, 0x6e747b)] {
        assert_eq!(small.get(x, 45) & 0xffffff, rgb);
    }
    for (fb, scale) in [(&small, 1), (&double, 2)] {
        for x in 544 * scale..548 * scale {
            assert_eq!(fb.get(x, 45 * scale) & 0xffffff, 0xb9d1ea);
        }
        for x in [543, 548] {
            assert_ne!(fb.get(x * scale, 45 * scale) & 0xffffff, 0xb9d1ea);
        }
    }
    for x in [325, 620] {
        for y in 34..37 {
            for offset in 0..2 {
                assert_eq!(double.get(x * 2, y * 2 + offset), small.get(x, y));
            }
        }
    }
}

#[test]
fn details_columns_use_the_native_font_when_the_cell_has_room() {
    use bevel_core::kit_letters;
    let f = folder(false);
    let mut fb = Framebuffer::new(800, 320, 0);
    let (_, lines) = kit_letters::record(true, || f.paint(&mut fb, &WIN7_DIALOGS, &fonts()));
    for name in ["Date modified", "Type", "1/13/2023 8:00 AM", "File folder", "Notes.txt"] {
        let line = lines.iter().find(|op| op.text == name).unwrap_or_else(|| panic!("missing {name}"));
        for q in [6, 8] {
            let (sheet, factor, _) = kit_letters::laid(line, Scale::from_quarters(q));
            assert_eq!(sheet.em_pixels(), 3 * q);
            assert_eq!(factor, 1.0, "{name}");
        }
    }
}

#[test]
fn narrow_windows_clip_the_navigation_row_at_the_frame() {
    for basic in [true, false] {
        let mut f = folder(basic);
        assert_eq!(seven::MIN, (161, 243));
        // Match the half pixel at 150% for odd logical widths as well.
        f.resize((801, 243), false);
        let odd = paint(&f, 6);
        f.resize((800, 243), false);
        let wide = [4, 6, 8].map(|q| paint(&f, q));
        for (w, search) in [(161, None), (300, None), (400, Some(313)), (435, Some(313)), (480, Some(317)), (620, Some(369))] {
            f.resize((w, 243), false);
            assert_eq!(f.rect(Part::Seven(Hit::Search)).map(|r| r.x - 8), search);
            assert_eq!(f.hit(w - 6, 44), None);
            for (q, normal) in [4, 6, 8].into_iter().zip(&wide) {
                let normal = if w % 2 == 1 && q == 6 { &odd } else { normal };
                let b = paint(&f, q);
                // Compare the same scan lines. The frame has a vertical gradient.
                if basic {
                    // At fractional scale the width changes filter rounding by one level.
                    let tolerance = u8::from(q == 6);
                    for y in 34 * q / 4..58 * q / 4 {
                        for dx in 1..=2 * q {
                            let a = b.get(b.width - dx, y);
                            let c = normal.get(normal.width - dx, y);
                            for (a, c) in a.to_le_bytes().into_iter().zip(c.to_le_bytes()) {
                                assert!(a.abs_diff(c) <= tolerance, "width {w}, scale {q}/4 at {dx} from right, y {y}");
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn current_folder_search_handles_new_snapshots_and_restores_the_right_ids() {
    let mut f = folder(false);
    f.press(f.hit(592, 45), 592, 45);
    f.typed('T');
    f.typed('x');
    f.typed('T');
    assert_eq!(f.view.items.len(), 2);
    let kept = f.view.items[0].id.clone();
    f.view.select(0, true);
    let mut items = sample();
    items.retain(|i| i.id == kept || i.folder);
    f.set_items(items);
    assert_eq!(f.view.items.len(), 1);
    f.key(Key::Escape, Mods::default());
    assert_eq!(f.view.items.len(), 3);
    assert_eq!(f.view.items[f.view.selection()[0]].id, kept);
    assert!(!f.has_caret());
}
#[test]
fn typed_places_breadcrumb_children_and_history_keep_their_destinations() {
    let mut f = folder(false);
    let home = Place::Folder(r"D:\Home".into());
    let now = Place::Folder(DIRECTORY.into());
    let mut h = History::new(home.clone());
    h.go(now.clone());
    f.press(f.hit(450, 45), 450, 45);
    assert!(f.field.focused);
    f.typed('a');
    f.key(Key::Escape, Mods::default());
    assert!(!f.field.focused);
    assert_eq!(f.field.text, DIRECTORY);
    f.seven_destination(Hit::History, &h);
    assert!(matches!(f.seven_destination(Hit::Row(1), &h), Some(Destination::Back(1))));
    f.seven_destination(Hit::Children(2), &h);
    assert_eq!(f.seven_waiting(), Some(r"D:\Home"));
    f.seven_children("other", vec![]);
    assert_eq!(f.seven_waiting(), Some(r"D:\Home"));
    f.seven_children(r"D:\Home", vec![("Projects".into(), now.clone())]);
    assert!(matches!(f.seven_destination(Hit::Row(0),&h),Some(Destination::Place(p)) if p==now));
    f.seven_typed(home.clone());
    f.seven_destination(Hit::Typed, &h);
    assert!(matches!(f.seven_destination(Hit::Row(0),&h),Some(Destination::Place(p)) if p==home));
}
