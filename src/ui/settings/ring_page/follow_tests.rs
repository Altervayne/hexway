//! The page when something changes under it: a sheet that goes, a list that
//! changes under a press, keys held down and double clicks.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::sample_tests::{Desk, FULL, ring_model};
use super::{RingAction, RingPart};
use crate::config::store_from_text;
use crate::render::LogicalPoint;
use crate::ui::settings::outcome::{SettingsAction, SettingsOutcome};
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::start::{PathKind, StartButton, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent};

const CONTROL: StartModifiers = StartModifiers { control: true, alt: false, shift: false };

pub(super) const SMALL: &str = "[command.c]\nname = Build\nkind = open\ntarget = path:C:\\x\n[command.d]\nname = Test\nkind = open\n\
    target = path:C:\\y\n[ring_item.a]\nslot = 1\ntarget = builtin:lock\n[ring_item.b]\nslot = 2\ntarget = builtin:terminal\n";

/// One item short of a full ring.
fn nearly_full() -> Desk {
    let mut desk = Desk::new("");
    for _ in 0..7 {
        desk.press(RingPart::Add);
        desk.press(RingPart::Offer(0));
    }
    desk
}

pub(super) fn on(part: RingPart) -> Option<Target> {
    Some(Target::Ring(part))
}

pub(super) fn place(desk: &Desk, part: RingPart) -> LogicalPoint {
    let (bounds, _) = desk.view.hits.iter().find(|(_, target)| *target == Target::Ring(part)).expect("drawn");
    LogicalPoint { x: bounds.left + 6.0, y: bounds.top + 6.0 }
}

fn down(desk: &mut Desk, position: LogicalPoint, now: Instant) -> SettingsOutcome {
    let (button, modifiers) = (StartButton::Primary, StartModifiers::default());
    desk.view.on_pointer(StartPointerEvent::Pressed { position, button, modifiers, touch: false }, now)
}

fn up(desk: &mut Desk, position: LogicalPoint, now: Instant) -> SettingsOutcome {
    let (button, modifiers) = (StartButton::Primary, StartModifiers::default());
    desk.view.on_pointer(StartPointerEvent::Released { position, button, modifiers }, now)
}

pub(super) fn click(desk: &mut Desk, position: LogicalPoint, now: Instant) {
    let pressed = down(desk, position, now);
    desk.act(pressed);
    let released = up(desk, position, now);
    desk.act(released);
}

#[test]
fn a_sheet_that_goes_with_its_second_ring_leaves_nothing_for_enter_to_add() {
    let mut desk = Desk::new(SMALL);
    desk.press(RingPart::Add);
    desk.press(RingPart::Second);
    desk.type_text("Tools");
    desk.key(StartKey::Enter);
    assert!(desk.view.ring_shown().is_some());
    desk.press(RingPart::Add);
    assert_eq!(desk.view.focus, on(RingPart::Offer(0)));
    desk.key_with(StartKey::Undo, CONTROL);
    assert!(!desk.view.ring_sheet_open() && desk.view.ring_shown().is_none());
    assert_eq!(desk.view.focus, on(RingPart::Add));
    // Enter opens the sheet of the first ring, and adds nothing.
    let before = desk.file();
    desk.key(StartKey::Enter);
    assert!(desk.view.ring_sheet_open());
    assert_eq!(desk.file(), before);
}

#[test]
fn a_ring_removed_from_the_file_takes_its_sheet_and_the_focus_along() {
    let mut desk = Desk::new("[ring_item.a]\nslot = 1\nname = More\n");
    desk.press(RingPart::Slot(0));
    desk.press(RingPart::Add);
    desk.store = store_from_text(SMALL);
    desk.refresh();
    assert!(!desk.view.ring_sheet_open());
    assert_eq!(desk.view.focus, on(RingPart::Add));
}

#[test]
fn a_ring_filled_from_the_file_closes_the_name_being_typed() {
    let mut desk = nearly_full();
    desk.press(RingPart::Add);
    desk.press(RingPart::Second);
    desk.type_text("Tools");
    let text = desk.file().join("\n") + "\n[ring_item.last]\nslot = 8\ntarget = builtin:lock\n";
    desk.store = store_from_text(&text);
    desk.refresh();
    assert!(desk.view.field.is_none() && !desk.view.ring_sheet_open());
    assert_eq!(desk.view.focus, on(RingPart::Slot(7)));
    let before = desk.file();
    desk.type_text("y");
    desk.key(StartKey::Tab);
    assert_eq!(desk.file(), before);
}

#[test]
fn no_part_of_the_sheet_answers_without_it() {
    let mut desk = Desk::new(SMALL);
    let parts = [
        RingPart::Offer(0),
        RingPart::Second,
        RingPart::AddSecond,
        RingPart::Close,
        RingPart::Browse(PathKind::File),
        RingPart::Browse(PathKind::Folder),
    ];
    for target in parts.map(Target::Ring).into_iter().chain([Target::Segment(RowId::RingFilter, 1)]) {
        assert_eq!(desk.view.activate(target, Instant::now()).action, SettingsAction::None, "{target:?}");
    }
}

#[test]
fn space_and_delete_held_down_act_once() {
    let mut desk = Desk::new(SMALL);
    desk.view.focus = on(RingPart::Add);
    desk.type_text(" ");
    assert_eq!(desk.view.focus, on(RingPart::Offer(0)));
    desk.hold_space();
    assert!(desk.view.ring_sheet_open());
    desk.type_text(" ");
    let after = desk.names();
    assert_eq!(after.len(), 3);
    for _ in 0..3 {
        desk.hold_space();
    }
    assert_eq!(desk.names(), after);
    assert!(!desk.view.ring_sheet_open(), "Add is not pressed again");
    desk.view.focus = on(RingPart::Slot(0));
    let held = StartKeyEvent::Pressed { key: StartKey::Delete, modifiers: StartModifiers::default(), repeat: true };
    let outcome = desk.view.on_key(held, Instant::now());
    desk.act(outcome);
    assert_eq!(desk.names(), after);
    desk.key(StartKey::Delete);
    assert_ne!(desk.names(), after);
}

#[test]
fn a_held_space_still_types_in_the_name() {
    let mut desk = Desk::new(SMALL);
    desk.press(RingPart::Add);
    desk.press(RingPart::Second);
    desk.type_text("a ");
    desk.hold_space();
    assert_eq!(desk.view.ring_name_text(), "a  ");
}

#[test]
fn filling_the_last_slot_leaves_the_focus_on_a_part_that_answers() {
    let mut desk = nearly_full();
    desk.press(RingPart::Add);
    // As a picked path does: the sheet closes, then the item comes.
    desk.view.ring_item_added();
    let edit = ring_model(&desk.store).offers[0].add.clone();
    let add = RingAction::Edit { parent: None, edit, said: None };
    desk.act(SettingsOutcome::action(SettingsAction::Ring(add)));
    assert!(desk.view.model.ring.is_full());
    assert_eq!(desk.view.focus, on(RingPart::Slot(7)));
    assert!(desk.shows(RingPart::Slot(7)));
}

#[test]
fn a_press_on_an_offer_adds_that_one_or_nothing_when_the_list_changes_under_it() {
    let build = "[command.c]\nname = Build\nkind = open\ntarget = path:C:\\x\n";
    let test = "[command.d]\nname = Test\nkind = open\ntarget = path:C:\\y\n";
    for (gone, pressed) in [(build, on(RingPart::Offer(0))), (test, None)] {
        assert!(SMALL.contains(gone));
        let mut desk = Desk::new(SMALL);
        desk.press(RingPart::Add);
        // On "Test", the second offer.
        let at = place(&desk, RingPart::Offer(1));
        let now = Instant::now();
        let _ = down(&mut desk, at, now);
        desk.store = store_from_text(&SMALL.replace(gone, ""));
        desk.refresh();
        assert_eq!(desk.view.pressed, pressed);
        // Another offer is under the pointer now: letting go adds none.
        let outcome = up(&mut desk, at, now);
        desk.act(outcome);
        assert_eq!(desk.names(), ["Lock", "Terminal"]);
    }
    let mut desk = Desk::new(SMALL);
    desk.press(RingPart::Add);
    desk.key(StartKey::Down);
    desk.store = store_from_text(&SMALL.replace(build, ""));
    desk.refresh();
    desk.key(StartKey::Enter);
    assert_eq!(desk.names(), ["Lock", "Terminal", "Test"], "the focus stayed on its offer");
}

#[test]
fn a_press_on_a_cross_removes_nothing_when_the_lines_change_under_it() {
    let list = format!("[quick_ring]\neditor = list\n{SMALL}");
    let mut desk = Desk::new(&list);
    let at = place(&desk, RingPart::Remove(0));
    let now = Instant::now();
    let _ = down(&mut desk, at, now);
    desk.store = store_from_text(&list.replace("slot = 1", "slot = 3"));
    desk.refresh();
    let before = desk.file();
    let outcome = up(&mut desk, at, now);
    desk.act(outcome);
    assert_eq!(desk.file(), before);
}

#[test]
fn the_second_click_of_a_double_reaches_nothing_and_a_later_one_does() {
    let mut desk = Desk::new(&format!("[quick_ring]\neditor = list\n{SMALL}"));
    let start = Instant::now();
    let later = |ms: u64| start + Duration::from_millis(ms);
    let add = place(&desk, RingPart::Add);
    click(&mut desk, add, later(0));
    let before = desk.names();
    click(&mut desk, add, later(150));
    assert!(desk.view.ring_sheet_open());
    assert_eq!(desk.names(), before, "the second click adds nothing");
    let offer = place(&desk, RingPart::Offer(1));
    click(&mut desk, offer, later(2000));
    let (after, page) = (desk.names(), desk.view.page);
    assert_eq!(after.len(), 3);
    // Whatever lies under the offer, the second click leaves it alone.
    desk.view.hits.push((crate::render::LogicalRect { left: 0.0, top: 0.0, right: 4000.0, bottom: 4000.0 }, Target::Ring(RingPart::Remove(0))));
    let _ = down(&mut desk, offer, later(2150));
    let outcome = up(&mut desk, offer, later(2160));
    desk.act(outcome);
    assert_eq!((desk.names(), desk.view.page, desk.view.ring_sheet_open()), (after, page, false));
    let cross = place(&desk, RingPart::Remove(0));
    click(&mut desk, cross, later(2300));
    assert_eq!(desk.names()[0], "-", "another place answers at once");
}

#[test]
fn what_an_item_can_be_made_of_is_held_only_while_the_sheet_is_open() {
    let mut desk = Desk::new(FULL);
    desk.delete(4);
    assert!(desk.view.model.ring.offers.is_empty());
    let outcome = desk.view.activate(Target::Ring(RingPart::Add), Instant::now());
    assert_eq!(outcome.action, SettingsAction::Ring(RingAction::Offer), "opening asks for the list");
    desk.act(outcome);
    assert!(!desk.view.model.ring.offers.is_empty());
    desk.key(StartKey::Escape);
    assert!(desk.view.model.ring.offers.is_empty());
    // Opened again, the same list still takes the focus.
    desk.press(RingPart::Add);
    assert_eq!(desk.view.focus, on(RingPart::Offer(0)));
}
