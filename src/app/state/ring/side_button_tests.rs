//! A ring the mouse side button opened, steered without a window or a hook: a
//! hold, a tap and a flick as with the shortcut, and what only the button does.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::pointer::PointerJump;
use super::second_ring_tests::with_second;
use super::steer::Steering;
use super::steer_tests::{FRONT, MAIN, MIDDLE, PRESSED, at, click, four_items, heard, held_by_button, mouse, opened_on};
use crate::platform::{MouseButton, MouseEvent, RingInput, RingKey};
use crate::ring::{Aim, Answer};

fn held() -> Steering {
    held_by_button(four_items())
}

#[test]
fn a_hold_a_flick_a_tap_and_the_hub_are_the_shortcut_s() {
    let mut ring = held();
    assert_eq!(mouse(&mut ring, MouseEvent::Moved { position: at(960, 440) }), Answer::Redraw);
    assert_eq!(ring.aim(), Some(Aim::Slot(0)));
    let up = |place, after| heard(RingInput::ButtonUp(place), after);
    assert!(matches!(ring.hear(up(at(1060, 540), 600), FRONT), Answer::Run(choice) if choice.slot == 1));
    assert!(matches!(held().hear(up(at(1300, 540), 40), FRONT), Answer::Run(choice) if choice.slot == 1), "a flick");
    assert_eq!(held().hear(up(MIDDLE, 600), FRONT), Answer::Close, "the hub cancels");
    let mut ring = held();
    assert_eq!(ring.hear(up(MIDDLE, 100), FRONT), Answer::Redraw, "a tap");
    assert_eq!((ring.focus(), ring.shows_numbers()), (Some(0), true));
    assert!(matches!(ring.hear(heard(RingInput::Key(RingKey::Digit(3)), 700), FRONT), Answer::Run(choice) if choice.slot == 2));
    assert_eq!(held().press_again(Duration::from_millis(PRESSED + 700)), Answer::Close, "the button or the shortcut");
    assert_eq!(held().hear(heard(RingInput::Key(RingKey::Escape), 300), FRONT), Answer::Close);
    assert_eq!(held().hear(up(at(1060, 540), 600), 8), Answer::Close, "another window came to the front");
}

#[test]
fn a_flick_let_go_before_the_ring_showed_is_judged_from_the_press() {
    let mut ring = held();
    let shift = at(200, 0);
    ring.pointer_jumped(PointerJump { at: Duration::from_millis(PRESSED + 40), from: MIDDLE, shift });
    let up = heard(RingInput::ButtonUp(at(760, 640)), 30);
    assert!(matches!(ring.hear(up, FRONT), Answer::Run(choice) if choice.slot == 2), "straight down");
}

#[test]
fn a_push_into_a_second_ring_let_go_at_once_leaves_it_open() {
    let mut ring = held_by_button(with_second());
    let there = at(960, 340);
    assert!(matches!(mouse(&mut ring, MouseEvent::Moved { position: there }), Answer::Moved(_)));
    assert!(!matches!(ring.hear(heard(RingInput::ButtonUp(there), 520), FRONT), Answer::Run(_) | Answer::Close));
    assert!(ring.first_hub().is_some(), "the second ring stands open");
}

#[test]
fn a_ring_the_shortcut_opened_does_not_hear_the_button_come_up() {
    let mut ring = opened_on(four_items(), MAIN, 1.0, MIDDLE).0;
    for input in [RingInput::ButtonUp(at(960, 440)), RingInput::ButtonUnheard, RingInput::ButtonDown(MIDDLE)] {
        assert_eq!(ring.hear(heard(input, 600), FRONT), Answer::Nothing, "{input:?}");
    }
    assert!(matches!(ring.hear(heard(RingInput::ShortcutReleased(Some(at(960, 440))), 700), FRONT), Answer::Run(_)));
}

#[test]
fn a_button_gone_unheard_leaves_the_ring_open_with_its_keys_and_its_late_release_picks_nothing() {
    let mut ring = held();
    mouse(&mut ring, MouseEvent::Moved { position: at(960, 440) });
    assert_eq!(ring.hear(heard(RingInput::ButtonUnheard, 900), FRONT), Answer::Redraw, "open, not run");
    assert!(ring.shows_numbers());
    assert_eq!(ring.hear(heard(RingInput::ButtonUp(at(960, 440)), 950), FRONT), Answer::Nothing);
    assert!(matches!(ring.hear(heard(RingInput::Key(RingKey::Digit(2)), 990), FRONT), Answer::Run(choice) if choice.slot == 1));
}

#[test]
fn with_no_keys_heard_a_hold_still_runs_and_a_tap_stands_open_for_the_mouse() {
    let mut ring = held();
    assert_eq!(ring.stand_open(), Answer::Nothing, "nothing was drawn for the keys");
    assert!(matches!(ring.hear(heard(RingInput::ButtonUp(at(960, 640)), 600), FRONT), Answer::Run(choice) if choice.slot == 2));
    let mut ring = held();
    ring.hear(heard(RingInput::Unheard, 20), FRONT);
    assert_eq!(ring.hear(heard(RingInput::ButtonUp(MIDDLE), 100), FRONT), Answer::Redraw);
    assert!(ring.focus().is_none() && !ring.shows_numbers(), "no key would do what they say");
    assert!(matches!(click(&mut ring, MouseButton::Left, at(960, 440)), Answer::Run(choice) if choice.slot == 0));
}
