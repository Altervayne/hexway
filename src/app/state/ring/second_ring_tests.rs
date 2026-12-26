//! A second ring steered without a window or a hook: pushed into while the
//! shortcut is held, opened by its number, and left one level at a time.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::content::{RingItems, Shown};
use super::pointer::{PointerJump, pixels};
use super::steer::Steering;
use super::steer_tests::{FRONT, MAIN, MIDDLE, PRESSED, at, heard, mouse, opened_as, opened_on};
use crate::config::store_from_text;
use crate::locale::Catalog;
use crate::platform::{
    MouseButton, MouseEvent, PhysicalPoint, PointerKind, PointerModifiers, RingInput, RingKey,
};
use crate::ring::{Aim, Answer, Shape};
use crate::ui::ring_face;

/// Four items, the first opening a second ring of two.
pub(super) fn with_second() -> RingItems {
    let text = "[ring_item.i1]\nslot = 1\nname = Capture\n[ring_inner.i1.a]\nslot = 1\ntarget = builtin:lock\n\
        [ring_inner.i1.b]\nslot = 2\ntarget = builtin:lock\n[ring_item.i4]\nslot = 4\ntarget = builtin:lock\n";
    RingItems::of(store_from_text(text).ring(), Catalog::english(), |item| ring_face(item.id.clone(), None, None))
}

#[test]
fn a_second_ring_shows_its_own_faces_the_name_of_its_item_and_the_way_back() {
    let names = |ring: &Steering| -> Vec<Option<String>> {
        ring.shown_faces().iter().map(|face| face.as_ref().map(|face| face.name.clone())).collect()
    };
    let text = |name: &str| Some(name.to_owned());
    let scale = 1.5;
    let (mut ring, _) = opened_on(with_second(), MAIN, scale, MIDDLE);
    assert_eq!(names(&ring), [text("i1"), None, None, text("i4")]);
    assert_eq!((ring.hub_words(), ring.first_hub()), (None, None));
    // Pushed into while the shortcut is held.
    let push = MouseEvent::Moved { position: at(960, 540 - 300) };
    assert!(matches!(mouse(&mut ring, push), Answer::Moved(_)));
    assert_eq!(names(&ring), [text("Back"), text("a"), text("b")]);
    assert_eq!(ring.layout().cells.len(), 3);
    assert_eq!(ring.hub_words(), Some("i1"));
    let hub = ring.first_hub().expect("the first hub stays");
    let centre = pixels(ring.centre_in_window());
    assert_eq!((centre.x, f64::from(centre.y) + hub.y * scale), (960, 540.0));
    // Its item runs on the release.
    let cell = ring.layout().cells[2].centre;
    let item = at(centre.x + (cell.x * scale) as i32, centre.y + (cell.y * scale) as i32);
    let release = heard(RingInput::ShortcutReleased(Some(item)), 900);
    assert!(matches!(ring.hear(release, FRONT), Answer::Run(choice) if (choice.slot, choice.inner) == (0, Some(1))));
    assert_eq!(ring.aim(), Some(Aim::Slot(2)), "the cell that stands while it runs");
}

#[test]
fn an_open_ring_of_signposts_keeps_its_plates_when_a_name_or_a_reason_lands() {
    let (mut ring, _) = opened_as(Shape::Signposts, with_second(), (MAIN, 1.0), MIDDLE);
    let before = ring.layout();
    assert!(before.cells.iter().all(|cell| cell.spoke.is_some()));
    let mut landed = with_second();
    let face = landed.faces.first[3].as_mut().expect("an item");
    face.name = "A longer name that came late".to_owned();
    face.why = Some("Not installed".to_owned());
    assert_eq!(ring.show(landed), Shown::InSight);
    assert_eq!(ring.layout(), before, "nothing moves under the pointer");
    assert!(matches!(mouse(&mut ring, MouseEvent::Moved { position: at(960, 340) }), Answer::Moved(_)));
    assert_eq!(ring.layout().cells.len(), 3);
    assert_eq!(ring.shown_faces().len(), 3);
}

#[test]
fn escape_leaves_a_second_ring_then_the_first() {
    let (mut ring, _) = opened_on(with_second(), MAIN, 1.0, MIDDLE);
    ring.hear(heard(RingInput::ShortcutReleased(Some(MIDDLE)), 100), FRONT);
    let mut press = |key| ring.hear(heard(RingInput::Key(key), 700), FRONT);
    let Answer::Moved(there) = press(RingKey::Digit(1)) else { panic!("no second ring") };
    let Answer::Moved(back) = press(RingKey::Escape) else { panic!("no way back") };
    assert_eq!((pixels(there).y, pixels(back).y), (-190, 190), "the pointer goes back to the first centre");
    assert_eq!(press(RingKey::Escape), Answer::Close);
}


/// A second ring pushed into while held, the pointer at its centre.
fn held_in_second() -> Steering {
    let (mut ring, _) = opened_on(with_second(), MAIN, 1.0, MIDDLE);
    assert!(matches!(mouse(&mut ring, MouseEvent::Moved { position: at(960, 340) }), Answer::Moved(_)));
    ring
}

#[test]
fn losing_the_hook_or_finding_the_shortcut_up_leaves_a_second_ring_open() {
    for (input, keys) in [(RingInput::Unheard, false), (RingInput::ShortcutWasUp, true)] {
        for away in [false, true] {
            let mut ring = held_in_second();
            let cell = ring.layout().cells[1].centre;
            mouse(&mut ring, MouseEvent::Moved { position: at(960 + cell.x as i32, 340 + cell.y as i32) });
            assert_eq!(ring.aim(), Some(Aim::Slot(1)));
            if away {
                assert_eq!(mouse(&mut ring, MouseEvent::Exited), Answer::Nothing);
            }
            assert_eq!(ring.hear(heard(input, 900), FRONT), Answer::Redraw, "{input:?} {away}");
            assert_eq!((ring.hub_words(), ring.shows_numbers()), (Some("i1"), keys));
        }
    }
}

/// The main button down at `place` and up again, `after` the press of the ring.
fn click_at(ring: &mut Steering, place: PhysicalPoint, after: u64) -> Answer {
    let (at, button, modifiers) = (Duration::from_millis(PRESSED + after), MouseButton::Left, PointerModifiers::default());
    ring.on_mouse(at, MouseEvent::Pressed { button, position: place, modifiers, kind: PointerKind::Mouse, front: None });
    ring.on_mouse(at, MouseEvent::Released { button, position: place, modifiers })
}

#[test]
fn a_double_click_on_a_parent_or_on_back_changes_ring_once() {
    let open = || {
        let (mut ring, _) = opened_on(with_second(), MAIN, 1.0, MIDDLE);
        ring.hear(heard(RingInput::ShortcutReleased(Some(MIDDLE)), 100), FRONT);
        ring
    };
    let turn = |ring: &mut Steering, place: PhysicalPoint, after: u64| {
        let Answer::Moved(shift) = click_at(ring, place, after) else { panic!("no other ring") };
        let shift = pixels(shift);
        ring.pointer_jumped(PointerJump { at: Duration::from_millis(PRESSED + after), from: place, shift });
        at(place.x + shift.x, place.y + shift.y)
    };
    let mut ring = open();
    let hub = turn(&mut ring, at(960, 450), 1_000);
    assert_eq!(click_at(&mut ring, at(hub.x + 1, hub.y), 1_200), Answer::Nothing, "the pointer stayed");
    assert_eq!(ring.hub_words(), Some("i1"));
    let hub = turn(&mut ring, at(hub.x, hub.y + 90), 3_000);
    assert_eq!(click_at(&mut ring, hub, 3_200), Answer::Nothing, "the ring moved the pointer meanwhile");
    assert_eq!(ring.hub_words(), None, "back on the first ring");
    assert_eq!(click_at(&mut ring, hub, 3_300), Answer::Close, "a third click is one of its own");
    // Too late, or too far.
    for (across, after) in [(0, 1_501), (3, 1_200)] {
        let mut ring = open();
        let hub = turn(&mut ring, at(960, 450), 1_000);
        assert_eq!(click_at(&mut ring, at(hub.x + across, hub.y), after), Answer::Close, "{across} {after}");
    }
}

#[test]
fn the_pointer_goes_along_only_from_the_ring_s_own_screen() {
    let ring = held_in_second();
    for (place, along) in [(at(0, 0), true), (at(1919, 1079), true), (at(1920, 500), false), (at(-1, 500), false), (at(900, 1080), false)] {
        assert_eq!(ring.takes_along(Some(place)), along, "{place:?}");
    }
    assert!(ring.takes_along(None), "not known: the move is tried, and refused");
}

#[test]
fn what_changes_in_a_ring_that_is_not_drawn_is_told_apart() {
    let renamed = |second: bool| {
        let mut items = with_second();
        let faces = if second { &mut items.faces.second[0] } else { &mut items.faces.first };
        *faces.last_mut().expect("a slot") = Some(ring_face("Renamed".to_owned(), None, None));
        items
    };
    let (mut first, _) = opened_on(with_second(), MAIN, 1.0, MIDDLE);
    assert_eq!(first.show(with_second()), Shown::Same);
    assert_eq!(first.show(renamed(true)), Shown::OutOfSight);
    assert_eq!(first.show(renamed(false)), Shown::InSight);
    assert_eq!(held_in_second().show(renamed(false)), Shown::OutOfSight);
    assert_eq!(held_in_second().show(renamed(true)), Shown::InSight);
    // Its hub shows the parent's name.
    let mut items = with_second();
    items.faces.first[0] = Some(ring_face("Renamed".to_owned(), None, None));
    assert_eq!(held_in_second().show(items), Shown::InSight);
}
