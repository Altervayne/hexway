//! The sheet that adds an item: what it lists, what answers while it is open,
//! and all of it by keyboard and by pointer.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::RingPart;
use super::sample_tests::{Desk, FULL};
use crate::config::RingSpot;
use crate::render::{LogicalPoint, LogicalSize};
use crate::ui::settings::SETTINGS_MINIMUM_SIZE;
use crate::ui::settings::geometry::STATUS_HEIGHT;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::start::{PathKind, StartButton, StartKey, StartModifiers, StartPointerEvent};

const ONE: &str = "[command.c]\nname = Project folder\nkind = open\ntarget = path:C:\\Projects\n\
    [routine.r]\nname = Morning setup\n[hive.h]\nname = Design\n[ring_item.a]\nslot = 1\ntarget = builtin:lock\n";

fn open() -> Desk {
    let mut desk = Desk::new(ONE);
    desk.press(RingPart::Add);
    desk
}

fn offers(desk: &Desk) -> Vec<usize> {
    desk.view.model.ring.offered()
}

#[test]
fn nothing_under_the_sheet_answers_but_the_caption() {
    let desk = open();
    for (_, target) in &desk.view.hits {
        let own = super::in_sheet(*target);
        let caption = matches!(target, Target::Caption(_) | Target::Undo | Target::Redo);
        assert!(own || caption, "{target:?}");
    }
    assert!(desk.view.hits.iter().any(|(_, target)| matches!(target, Target::Caption(_))));
    let at = desk.view.regions().rail;
    let corner = LogicalPoint { x: at.left + 20.0, y: at.bottom - 20.0 };
    assert_eq!(desk.view.hit_at(corner), None);
}

#[test]
fn a_click_on_an_offer_adds_it_and_one_on_the_sheet_does_nothing() {
    let mut desk = open();
    let click = |desk: &mut Desk, target: Target| {
        let (bounds, _) = *desk.view.hits.iter().find(|(_, hit)| *hit == target).expect("drawn");
        let position = LogicalPoint { x: bounds.left + 6.0, y: bounds.top + 6.0 };
        let (button, modifiers) = (StartButton::Primary, StartModifiers::default());
        desk.view.on_pointer(StartPointerEvent::Pressed { position, button, modifiers, touch: false }, Instant::now());
        let outcome = desk.view.on_pointer(StartPointerEvent::Released { position, button, modifiers }, Instant::now());
        desk.act(outcome);
    };
    click(&mut desk, Target::Ring(RingPart::Sheet));
    assert!(desk.view.ring_sheet_open());
    click(&mut desk, Target::Ring(RingPart::Offer(1)));
    assert!(!desk.view.ring_sheet_open());
    assert_eq!(desk.names(), ["Lock", "Morning setup"]);
}

#[test]
fn the_filter_keeps_one_kind_and_the_arrows_walk_it_to_the_second_ring() {
    let mut desk = open();
    assert_eq!(desk.view.focus, Some(Target::Ring(RingPart::Offer(0))));
    desk.key(StartKey::Up);
    assert_eq!(desk.view.focus, Some(Target::Segment(RowId::RingFilter, 0)));
    for kept in [vec![0], vec![1], vec![2], vec![3, 4, 5], vec![10, 11, 12, 13], vec![6, 7, 8, 9]] {
        desk.key(StartKey::Right);
        assert_eq!(offers(&desk), kept);
    }
    desk.key(StartKey::Right);
    assert_eq!(offers(&desk), [6, 7, 8, 9], "the filter ends there");
    for at in [6, 7, 8, 9] {
        desk.key(StartKey::Down);
        assert_eq!(desk.view.focus, Some(Target::Ring(RingPart::Offer(at))));
        assert!(desk.shows(RingPart::Offer(at)));
    }
    desk.key(StartKey::Down);
    assert_eq!(desk.view.focus, Some(Target::Ring(RingPart::Second)));
    desk.key(StartKey::Up);
    desk.key(StartKey::Enter);
    assert_eq!(desk.names(), ["Lock", "This PC"]);
    assert_eq!(desk.view.focus, Some(Target::Ring(RingPart::Add)));
}

#[test]
fn a_long_list_follows_the_focus_and_the_wheel_in_the_least_window() {
    let mut desk = open();
    desk.view.set_size(SETTINGS_MINIMUM_SIZE);
    desk.draw();
    assert!(!desk.shows(RingPart::Offer(13)));
    for _ in 0..13 {
        desk.key(StartKey::Down);
        let Some(Target::Ring(part)) = desk.view.focus else { panic!("an offer") };
        assert!(desk.shows(part), "{part:?}");
    }
    let wheel = |notches: i32| StartPointerEvent::Wheel { delta: notches * 120, control: false };
    desk.view.on_pointer(wheel(50), Instant::now());
    desk.draw();
    assert!(desk.shows(RingPart::Offer(0)) && !desk.shows(RingPart::Offer(13)));
    let bottom = desk.view.hits.iter().filter(|(_, target)| super::in_sheet(*target)).map(|(at, _)| at.bottom).fold(0.0, f32::max);
    assert!(bottom <= SETTINGS_MINIMUM_SIZE.height);
    // One stop for the whole list: the filter, an offer, the second ring,
    // two ways to pick a path, Close.
    let mut seen = vec![desk.view.focus];
    desk.view.focus = None;
    seen.clear();
    for _ in 0..6 {
        desk.key(StartKey::Tab);
        seen.push(desk.view.focus);
    }
    desk.key(StartKey::Tab);
    assert_eq!(desk.view.focus, seen[0], "round again");
    assert!(seen.contains(&Some(Target::Ring(RingPart::Browse(PathKind::Folder)))));
}

#[test]
fn escape_closes_the_name_then_the_sheet_and_a_blank_name_adds_nothing() {
    let mut desk = open();
    desk.press(RingPart::Second);
    assert!(!desk.shows(RingPart::AddSecond), "nothing typed yet");
    desk.key(StartKey::Enter);
    desk.type_text("  ");
    desk.key(StartKey::Enter);
    assert_eq!(desk.names(), ["Lock"]);
    desk.type_text("Tools");
    desk.key(StartKey::Tab);
    assert_eq!((desk.names(), desk.view.ring_name_text().trim()), (vec!["Lock".to_owned()], "Tools"), "kept, not added");
    desk.view.begin_field(Some(RowId::RingName));
    desk.key(StartKey::Escape);
    assert!(desk.view.ring_sheet_open());
    assert_eq!(desk.view.focus, Some(Target::Ring(RingPart::Second)));
    desk.key(StartKey::Escape);
    assert!(!desk.view.ring_sheet_open());
    assert_eq!(desk.view.focus, Some(Target::Ring(RingPart::Add)));
}

#[test]
fn picking_a_path_leaves_the_sheet_open_until_something_is_picked() {
    let mut desk = open();
    let outcome = desk.view.activate(Target::Ring(RingPart::Browse(PathKind::Folder)), Instant::now());
    let asked = super::RingAction::PickPath { parent: None, spot: RingSpot::Free, kind: PathKind::Folder };
    assert_eq!(outcome.action, SettingsAction::Ring(asked));
    assert!(desk.view.ring_sheet_open());
    desk.view.ring_item_added();
    assert!(!desk.view.ring_sheet_open());
}

/// The caption takes its presses itself, wherever the sheet is drawn.
#[test]
fn the_sheet_stays_between_the_caption_and_the_status_bar_at_every_size() {
    for name in [false, true] {
        let mut desk = open();
        if name {
            desk.press(RingPart::Second);
        }
        for (width, height) in [(720.0, 520.0), (720.0, 1080.0), (960.0, 560.0), (960.0, 680.0), (1900.0, 520.0), (2560.0, 1400.0)] {
            desk.view.set_size(LogicalSize { width, height });
            desk.draw();
            let caption = desk.view.caption_layout();
            let parts: Vec<_> = desk.view.hits.iter().filter(|(_, target)| super::in_sheet(*target)).collect();
            assert!(parts.len() > 5);
            for (at, target) in parts {
                assert!(at.top >= caption.height && at.bottom <= height - STATUS_HEIGHT, "{target:?} {at:?} in {width}x{height}");
                for taken in caption.buttons.iter().chain(&caption.controls) {
                    let apart = at.right <= taken.left || taken.right <= at.left || at.bottom <= taken.top || taken.bottom <= at.top;
                    assert!(apart, "{target:?} and {taken:?}");
                }
            }
        }
    }
}

#[test]
fn the_sheet_names_the_slot_it_fills() {
    let mut desk = Desk::new(FULL);
    desk.delete(4);
    desk.press(RingPart::Add);
    assert_eq!(desk.view.model.ring.next_free(), 4);
    desk.view.set_size(LogicalSize { width: 1900.0, height: 1200.0 });
    desk.draw();
    assert!(desk.shows(RingPart::Close));
}
