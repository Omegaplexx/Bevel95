use super::*;
use bevel_core::{
    folder::{
        art::DriveKind,
        pane::{NodeKind, NodeSpec},
        seven::navigation::{LINKS, NET, PC, TARGETS, Zone},
    },
    kit::Controller,
};

fn row(id: &str, name: &str, kind: NodeKind, has_rows: bool) -> NodeSpec {
    NodeSpec { id: id.into(), name: name.into(), kind, hidden: false, has_rows }
}
fn window() -> (FolderWindow, u64) {
    let mut f = folder(false);
    f.resize((800, 516), false);
    let (id, reads) = f.seven_tree_reads().unwrap();
    assert_eq!(reads, [LINKS]);
    let targets = [(1, r"E:\Downloads"), (2, r"D:\Private"), (6, r"D:\Shared")];
    f.seven_tree_rows(
        id,
        LINKS,
        Some(targets.map(|(i, path)| row(path, TARGETS[i], NodeKind::PlaceFolder, false)).into()),
    );
    (f, id)
}
fn toggle(f: &mut FolderWindow, x: i32, y: i32) {
    let hit = f.hit(x, y);
    assert!(matches!(hit, Some(Part::Seven(Hit::Pane(Zone::Arrow(_))))));
    assert_eq!(f.press(hit, x, y), Press::Done);
}
fn activate(f: &mut FolderWindow, effects: &[Effect<Part>]) -> Option<Place> {
    let Some(Effect::Activate(Part::Seven(hit))) = effects.last() else { panic!("{effects:?}") };
    match f.seven_destination(*hit, &History::new(Place::Desktop)) {
        Some(Destination::Place(p)) => Some(p),
        None => None,
        _ => panic!("unexpected history move"),
    }
}
fn click(f: &mut FolderWindow, y: i32) -> Option<Place> {
    let mut c = Controller::<Part>::default();
    assert_eq!(c.mouse_down(f, 75, y), [Effect::Capture]);
    let effects = c.mouse_up(f, 75, y);
    activate(f, &effects)
}

#[test]
fn links_and_library_members_resolve_to_their_actual_folders() {
    let (mut f, _) = window();
    assert_eq!(click(&mut f, 136), Some(Place::Desktop));
    assert_eq!(click(&mut f, 157), Some(Place::Folder(r"E:\Downloads".into())));
    assert_eq!(click(&mut f, 178), None);
    assert_eq!(f.hit(75, 199), Some(Part::Seven(Hit::Pane(Zone::Space))));
    assert_eq!(click(&mut f, 346), Some(Place::MyComputer));
    toggle(&mut f, 31, 241);
    assert_eq!(click(&mut f, 262), Some(Place::Folder(r"D:\Private".into())));
    assert_eq!(click(&mut f, 283), Some(Place::Folder(r"D:\Shared".into())));
    toggle(&mut f, 21, 115);
    // The two new Documents rows remain after the three Favorites rows close.
    assert_eq!(click(&mut f, 325), Some(Place::MyComputer));
}

#[test]
fn drives_are_lazy_and_answers_belong_to_one_window() {
    let (mut f, id) = window();
    assert!(!f.seven_tree_pending());
    toggle(&mut f, 21, 346);
    assert_eq!(f.seven_tree_reads(), Some((id, vec![PC.into()])));
    assert!(f.seven_tree_reads().is_none());
    let disk = row(r"D:\", "Local Disk (D:)", NodeKind::Drive(DriveKind::Fixed), true);
    f.seven_tree_rows(id + 1, PC, Some(vec![disk.clone()]));
    assert_eq!(f.hit(75, 367), Some(Part::Seven(Hit::Pane(Zone::Space))));
    f.seven_tree_rows(id, PC, Some(vec![disk]));
    toggle(&mut f, 31, 367);
    assert_eq!(f.seven_tree_reads(), Some((id, vec![r"D:\".into()])));
    f.seven_tree_rows(id, r"D:\", Some(vec![row(r"D:\Home", "Home", NodeKind::Folder, false)]));
    assert_eq!(click(&mut f, 388), Some(Place::Folder(r"D:\Home".into())));
    toggle(&mut f, 21, 346);
    toggle(&mut f, 21, 388);
    assert_eq!(f.seven_tree_reads(), Some((id, vec![NET.into()])));
    f.seven_tree_rows(id, NET, Some(vec![]));
    assert!(matches!(f.hit(21, 388), Some(Part::Seven(Hit::Pane(Zone::Row(_))))));
}

#[test]
fn moving_to_another_folder_cancels_a_held_shortcut() {
    let (mut f, _) = window();
    let mut c = Controller::<Part>::default();
    c.mouse_down(&mut f, 75, 157);
    f.seven_place(Place::Desktop);
    let up = c.mouse_up(&mut f, 75, 157);
    if up.len() > 1 {
        assert_eq!(activate(&mut f, &up), None);
    }
    c.mouse_down(&mut f, 75, 157);
    assert_eq!(c.mouse_up(&mut f, 75, 136), [Effect::Release]);
}

#[test]
fn keyboard_selection_waits_for_enter_and_does_not_delete_a_file() {
    let (mut f, _) = window();
    let plain = Mods::default();
    f.key(Key::Tab, Mods { shift: true, ..plain });
    for k in [Key::Home, Key::Down, Key::Delete] {
        assert_eq!(f.key(k, plain), Some(vec![]));
    }
    assert_eq!(f.alt_key_with_mods(Key::Enter, plain), Some(vec![]));
    let e = f.key(Key::Enter, plain).unwrap();
    assert_eq!(activate(&mut f, &e), Some(Place::Desktop));
    f.key(Key::Left, plain);
    f.key(Key::Left, plain);
    assert!(matches!(f.hit(75, 136), Some(Part::Seven(Hit::Pane(Zone::Space)))));
    f.key(Key::Right, plain);
    assert!(matches!(f.hit(75, 136), Some(Part::Seven(Hit::Pane(Zone::Row(_))))));
}

#[test]
fn splitter_clamps_and_layout_toggle_retains_the_width() {
    let (mut f, _) = window();
    let before = f.view.cell(0);
    let mut c = Controller::<Part>::default();
    assert_eq!(c.mouse_down(&mut f, 166, 185), [Effect::Capture]);
    c.mouse_move(&mut f, 0, 185);
    assert_eq!(f.view.cell(0).x, before.x - 92);
    c.mouse_move(&mut f, 232, 185);
    c.mouse_up(&mut f, 232, 185);
    assert_eq!(f.view.cell(0).x, before.x + 66);
    assert_eq!(menu_rows(&f, B::Organize)[8].action(Some(4)), Some(commands::Action::ToggleNavigation));
    f.seven_toggle_pane();
    assert!(!f.seven_pane_visible());
    assert_eq!(f.view.cell(0).x, before.x - 159);
    f.seven_toggle_pane();
    assert_eq!(f.view.cell(0).x, before.x + 66);
    assert_eq!(f.view.cell(0).y, before.y);
}

#[test]
fn late_links_keep_the_first_row_and_hover_animation_comes_to_rest() {
    let mut f = folder(false);
    let first = f.hit(75, 115);
    let (id, _) = f.seven_tree_reads().unwrap();
    f.seven_tree_rows(id, LINKS, Some(vec![]));
    assert_eq!(first, f.hit(75, 115));
    f.hover(75, 115);
    assert!(f.seven_arrows_moving());
    for _ in 0..7 {
        f.seven_fade_arrows();
    }
    assert!(!f.seven_arrows_moving());
    f.wheel(-1);
    assert_ne!(first, f.hit(75, 115));
    f.wheel(1);
    assert_eq!(first, f.hit(75, 115));
    f.pointer_left();
    assert!(f.seven_arrows_moving());
    for _ in 0..7 {
        f.seven_fade_arrows();
    }
    assert!(!f.seven_arrows_moving());
}
