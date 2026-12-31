//! The items' card over a real settings file: each edit written, read back
//! and walked back; second rings filled and emptied; a full ring; all of it
//! by keyboard; and the size, locked or not.

// -- Crate Imports --
use super::RingPart;
use super::sample_tests::{Desk, FULL};
use crate::ring::Shape;
use crate::config::{HotkeyChord, HotkeyKey, RingSize, SettingKey, reload_config_file, reset_operations};
use crate::render::LogicalSize;
use crate::ui::settings::copy as settings_copy;
use crate::ui::settings::outcome::{HotkeyTarget, SettingsAction};
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::start::{StartKey, StartModifiers};

const ALT: StartModifiers = StartModifiers { alt: true, shift: false, control: false };

/// Three items, the second slot empty.
const GAP: &str = "[ring_item.a]\nslot = 1\ntarget = builtin:lock\n[ring_item.b]\nslot = 3\ntarget = builtin:terminal\n\
    [ring_item.c]\nslot = 4\ntarget = builtin:pick_colour\n";

/// `change` is written, and one Undo puts the file back.
fn round_trip(text: &str, change: impl Fn(&mut Desk), names: &[&str]) {
    let mut desk = Desk::new(text);
    let (file, ring) = (desk.file(), desk.store.ring().clone());
    change(&mut desk);
    assert_eq!(desk.names(), names);
    assert_ne!(desk.file(), file);
    desk.key(StartKey::Undo);
    assert_eq!(desk.store.ring(), &ring, "one Undo takes it back");
    // A section taken out comes back at the end of the file.
    let sorted = |mut lines: Vec<String>| {
        lines.retain(|line| !line.is_empty() && line != "[quick_ring]");
        lines.sort();
        lines
    };
    assert_eq!(sorted(desk.file()), sorted(file));
}

#[test]
fn each_edit_is_one_step_that_one_undo_takes_back() {
    round_trip(GAP, |desk| desk.shift(0, StartKey::Down), &["-", "Lock", "Terminal", "Pick colour"]);
    round_trip(GAP, |desk| desk.shift(3, StartKey::Up), &["Lock", "-", "Pick colour", "Terminal"]);
    round_trip(GAP, |desk| desk.delete(0), &["-", "-", "Terminal", "Pick colour"]);
    round_trip(GAP, |desk| desk.delete(3), &["Lock", "-", "Terminal", "-"]);
    round_trip(GAP, |desk| desk.press(RingPart::Shut(1)), &["Lock", "Terminal", "Pick colour"]);
    let add = |desk: &mut Desk| {
        desk.press(RingPart::Add);
        desk.press(RingPart::Offer(5));
    };
    round_trip(GAP, add, &["Lock", "Calculator", "Terminal", "Pick colour"]);
    round_trip("", |desk| desk.press(RingPart::Suggest), &["Capture", "Lock", "Terminal", "Pick colour"]);
}

#[test]
fn a_move_writes_slots_only_and_only_a_free_slot_has_a_cross() {
    let mut desk = Desk::new(GAP);
    assert!(desk.shows(RingPart::Shut(1)));
    for gone in [RingPart::Shut(0), RingPart::Shut(2), RingPart::Remove(0), RingPart::Gap(1), RingPart::Gap(2)] {
        assert!(!desk.shows(gone), "{gone:?}");
    }
    let before = desk.file();
    desk.shift(3, StartKey::Up);
    let changed: Vec<(String, String)> = before.into_iter().zip(desk.file()).filter(|(old, new)| old != new).collect();
    assert_eq!(changed.len(), 2);
    assert!(changed.iter().all(|(old, new)| old.starts_with("slot") && new.starts_with("slot")), "{changed:?}");
}

#[test]
fn a_second_ring_is_added_filled_reordered_and_emptied_on_the_same_card() {
    let mut desk = Desk::new("[ring_item.a]\nslot = 1\ntarget = builtin:lock\n");
    desk.press(RingPart::Add);
    desk.press(RingPart::Second);
    desk.type_text("Tools");
    desk.key(StartKey::Enter);
    let id = desk.view.ring_shown().expect("it shows, to be filled").to_owned();
    assert!(desk.names().is_empty());
    for offer in [0, 1] {
        desk.press(RingPart::Add);
        assert!(!desk.shows(RingPart::Second), "a second ring holds none");
        desk.press(RingPart::Offer(offer));
    }
    assert_eq!(desk.store.ring().ring(Some(&id)).expect("a ring").len(), 2);
    let names = desk.names();
    desk.shift(0, StartKey::Down);
    assert_eq!(desk.names(), [names[1].clone(), names[0].clone()]);
    desk.delete(1);
    desk.delete(0);
    assert_eq!(desk.view.ring_shown(), Some(id.as_str()), "the ring stays, with nothing in it");
    assert!(desk.names().is_empty() && desk.shows(RingPart::Add) && !desk.shows(RingPart::Suggest));
    desk.press(RingPart::Back);
    assert_eq!(desk.names(), ["Lock", "Tools"]);
    assert_eq!(desk.view.focus, Some(Target::Ring(RingPart::Slot(1))));
    desk.delete(1);
    assert!(!desk.file().iter().any(|line| line.contains("ring_inner")));
}

#[test]
fn undoing_the_second_ring_shown_goes_back_to_the_first() {
    let mut desk = Desk::new("[ring_item.a]\nslot = 1\ntarget = builtin:lock\n");
    desk.press(RingPart::Add);
    desk.press(RingPart::Second);
    desk.type_text("Tools");
    desk.press(RingPart::AddSecond);
    assert!(desk.view.ring_shown().is_some());
    desk.press(RingPart::Add);
    desk.key(StartKey::Undo);
    assert_eq!((desk.view.ring_shown(), desk.view.ring_sheet_open()), (None, false));
    assert_eq!(desk.names(), ["Lock"]);
}

#[test]
fn a_full_ring_takes_no_more_and_a_removed_item_frees_its_slot() {
    let mut desk = Desk::new(FULL);
    assert_eq!(desk.view.model.ring.count(), (8, 8));
    assert!(!desk.shows(RingPart::Add));
    desk.view.activate(Target::Ring(RingPart::Add), std::time::Instant::now());
    assert!(!desk.view.ring_sheet_open());
    desk.delete(2);
    desk.press(RingPart::Add);
    desk.press(RingPart::Offer(8));
    assert_eq!(desk.names()[2], "Calculator");
    assert_eq!(desk.view.focus, Some(Target::Ring(RingPart::Slot(2))), "Add is dimmed again");
    // A second ring holds seven.
    desk.press(RingPart::Slot(0));
    for held in 2..7 {
        assert_eq!(desk.view.model.ring.count(), (held, 7));
        desk.press(RingPart::Add);
        desk.press(RingPart::Offer(3));
    }
    assert!(!desk.shows(RingPart::Add));
}

#[test]
fn the_card_is_worked_by_keyboard_alone() {
    let mut desk = Desk::new(GAP);
    desk.view.show_ring_items();
    desk.draw();
    let focus = |desk: &Desk| match desk.view.focus {
        Some(Target::Ring(part)) => part,
        other => panic!("{other:?}"),
    };
    desk.key_with(StartKey::Tab, StartModifiers { shift: true, ..StartModifiers::default() });
    assert_eq!(focus(&desk), RingPart::Slot(0));
    desk.key(StartKey::Down);
    assert_eq!(focus(&desk), RingPart::Slot(1));
    // Alt and an arrow take the item along, the focus with it.
    desk.key(StartKey::Up);
    desk.key_with(StartKey::Down, ALT);
    assert_eq!(desk.names(), ["-", "Lock", "Terminal", "Pick colour"]);
    assert_eq!(focus(&desk), RingPart::Slot(1));
    desk.key_with(StartKey::Down, ALT);
    desk.key_with(StartKey::Down, ALT);
    assert_eq!(desk.names(), ["-", "Terminal", "Pick colour", "Lock"]);
    desk.key_with(StartKey::Down, ALT);
    assert_eq!(desk.names(), ["Lock", "Terminal", "Pick colour", "-"], "round to the first slot");
    desk.key(StartKey::Delete);
    assert_eq!(desk.names(), ["-", "Terminal", "Pick colour", "-"]);
    desk.key(StartKey::Delete);
    assert_eq!(desk.names(), ["Terminal", "Pick colour", "-"]);
    desk.key(StartKey::Tab);
    desk.key_with(StartKey::Tab, StartModifiers { shift: true, ..StartModifiers::default() });
    desk.key(StartKey::Delete);
    desk.key(StartKey::Enter);
    assert!(desk.view.ring_sheet_open());
}

#[test]
fn escape_leaves_a_second_ring_and_nothing_else_of_the_page() {
    let mut desk = Desk::new(FULL);
    desk.press(RingPart::Slot(0));
    desk.key(StartKey::Escape);
    assert_eq!((desk.view.ring_shown(), desk.view.page), (None, Page::QuickRing));
    desk.key(StartKey::Escape);
    assert_eq!(desk.view.page, Page::QuickRing);
}

#[test]
fn every_part_the_focus_moves_to_is_scrolled_into_view() {
    let mut desk = Desk::new(FULL);
    desk.focus_slot(0);
    for _ in 0..7 {
        desk.key_with(StartKey::Down, ALT);
        let (bounds, _) = *desk.view.hits.iter().find(|(_, target)| Some(*target) == desk.view.focus).expect("it answers");
        let viewport = desk.view.regions().viewport;
        assert!(viewport.top <= bounds.top && bounds.bottom <= viewport.bottom, "{bounds:?}");
    }
}

#[test]
fn the_size_is_written_locked_by_config_and_reset_with_the_items_kept() {
    let mut desk = Desk::new(GAP);
    let large = Target::Segment(RowId::RingSize, 2);
    let outcome = desk.view.activate(large, std::time::Instant::now());
    desk.act(outcome);
    assert_eq!(desk.view.model.settings.ring.size, RingSize::Large);
    assert!(desk.file().contains(&"size = large".to_owned()));
    let reset: Vec<_> = Page::QuickRing.keys().into_iter().flat_map(reset_operations).collect();
    let after = desk.store.with_operations(&reset).expect("applies").0;
    assert_eq!(after.ring(), desk.store.ring(), "the items stay");
    assert!(!after.line_texts().iter().any(|line| line.starts_with("size")));

    let config = reload_config_file(Some(b"[quick_ring]\nsize = small\nhotkey = ctrl+shift+space\n")).expect("read");
    let mut desk = Desk::with_config(GAP, config);
    assert!(desk.view.model.settings.is_locked(SettingKey::RingSize));
    // Tall enough for the row to show under the items.
    desk.view.set_size(crate::render::LogicalSize { width: 960.0, height: 1400.0 });
    desk.view.pending_row = Some(RowId::RingSize);
    desk.draw();
    let answers = |target: Target| desk.view.hits.iter().any(|(_, hit)| *hit == target);
    assert!(!answers(large) && !answers(Target::HotkeyChange(RowId::RingHotkey)));
    assert!(answers(Target::LockOpen(RowId::RingSize)));
    let items = desk.file();
    desk.delete(0);
    assert_ne!(desk.file(), items, "the items are not config.ini's");
}

#[test]
fn the_shape_shows_at_once_is_written_locked_by_config_and_reset() {
    let mut desk = Desk::new(FULL);
    // Tall enough for the row to show under the items.
    desk.view.set_size(LogicalSize { width: 960.0, height: 1400.0 });
    desk.draw();
    let signposts = Target::Segment(RowId::RingShape, 1);
    assert!(desk.view.hits.iter().any(|(_, hit)| *hit == signposts));
    let outcome = desk.view.activate(signposts, std::time::Instant::now());
    desk.act(outcome);
    assert_eq!(desk.view.model.settings.ring.shape, Shape::Signposts);
    assert!(desk.file().contains(&"shape = signposts".to_owned()));
    desk.draw();
    let reset: Vec<_> = Page::QuickRing.keys().into_iter().flat_map(reset_operations).collect();
    let after = desk.store.with_operations(&reset).expect("applies").0;
    assert!(!after.line_texts().iter().any(|line| line.starts_with("shape")));
    assert_eq!(after.ring(), desk.store.ring(), "the items stay");

    let config = reload_config_file(Some(b"[quick_ring]\nshape = comb\n")).expect("read");
    let mut desk = Desk::with_config(FULL, config);
    assert!(desk.view.model.settings.is_locked(SettingKey::RingShape) && !desk.view.model.settings.is_locked(SettingKey::RingSize));
    desk.view.pending_row = Some(RowId::RingShape);
    desk.draw();
    let answers = |target: Target| desk.view.hits.iter().any(|(_, hit)| *hit == target);
    assert!(!answers(signposts) && answers(Target::LockOpen(RowId::RingShape)));
}

#[test]
fn a_new_model_keeps_the_ring_shown_and_another_page_forgets_it() {
    let mut desk = Desk::new(FULL);
    desk.press(RingPart::Slot(0));
    desk.delete(0);
    assert_eq!(desk.view.ring_shown(), Some("a"));
    desk.view.go_to(Page::Hives);
    desk.view.go_to(Page::QuickRing);
    assert_eq!(desk.view.ring_shown(), None);
}

#[test]
fn a_shortcut_held_elsewhere_is_refused_on_the_page_s_own_row_with_its_reason() {
    let mut desk = Desk::new(GAP);
    let row = RowId::RingHotkey;
    let now = std::time::Instant::now();
    desk.view.activate(Target::HotkeyChange(row), now);
    let chord = HotkeyChord { control: true, alt: false, shift: true, key: HotkeyKey::Space };
    let (target, before) = (HotkeyTarget::QuickRing, desk.file());
    assert_eq!(desk.view.chord_held(chord).action, SettingsAction::Chord { target: target.clone(), chord });
    let reason = settings_copy::held_by(&HotkeyTarget::History, chord, "");
    desk.view.refuse_chord(reason.clone(), Some(chord));
    // Tall enough for the row to show under the items.
    desk.view.set_size(LogicalSize { width: 960.0, height: 1200.0 });
    desk.draw();
    assert_eq!(desk.view.note, Some((row, reason)));
    assert_eq!(desk.file(), before);
    assert!(desk.view.hits.iter().any(|(_, hit)| *hit == Target::HotkeySwap(row)), "it can be moved here");
    assert_eq!(desk.view.activate(Target::HotkeySwap(row), now).action, SettingsAction::TakeChord { target, chord });
}
