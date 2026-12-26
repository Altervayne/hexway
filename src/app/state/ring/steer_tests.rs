//! An open ring steered without a window or a hook: every way it closes, a
//! hold and a tap, the edges of screens of other scales, a refused pointer
//! move, and a window whose keys no hook hears.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::content::{RingItems, Shown};
use super::pointer::{PointerJump, pixels};
use super::steer::{RingPlace, RingPress, Steering};
use crate::config::store_from_text;
use crate::locale::Catalog;
use crate::platform::{
    MouseButton, MouseEvent, PhysicalPoint, PointerKind, PointerModifiers, RingHeard, RingInput, RingKey,
    ScreenRectangle,
};
use crate::ring::{Aim, Answer, Leaf, Shape, Slot};
use crate::screen_tools::DoubleClick;
use crate::ui::ring_face;

pub(super) const MAIN: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };
pub(super) const MIDDLE: PhysicalPoint = PhysicalPoint { x: 960, y: 540 };
pub(super) const PRESSED: u64 = 1_000;
const DOUBLE_CLICK: DoubleClick = DoubleClick { within: Duration::from_millis(500), apart: (4, 4) };
pub(super) const FRONT: isize = 7;

pub(super) fn at(x: i32, y: i32) -> PhysicalPoint {
    PhysicalPoint { x, y }
}

pub(super) fn four_items() -> RingItems {
    let text: String = (1..=4).map(|slot| format!("[ring_item.i{slot}]\nslot = {slot}\ntarget = builtin:lock\n")).collect();
    RingItems::of(store_from_text(&text).ring(), Catalog::english(), |item| ring_face(item.id.clone(), None, None))
}

fn opened(bounds: ScreenRectangle, scale: f64, pointer: PhysicalPoint) -> (Steering, PhysicalPoint) {
    opened_on(four_items(), bounds, scale, pointer)
}

pub(super) fn opened_on(items: RingItems, bounds: ScreenRectangle, scale: f64, pointer: PhysicalPoint) -> (Steering, PhysicalPoint) {
    opened_as(Shape::Comb, items, (bounds, scale), pointer)
}

/// A ring in the middle of the main screen, held by the side button.
pub(super) fn held_by_button(items: RingItems) -> Steering {
    let place = RingPlace { bounds: MAIN, scale: 1.0, shape: Shape::Comb, size: 1.0 };
    let press = RingPress { at: Duration::from_millis(PRESSED), pointer: MIDDLE, front: FRONT, by_button: true };
    Steering::new(items, place, press, DOUBLE_CLICK).0
}

pub(super) fn opened_as(shape: Shape, items: RingItems, (bounds, scale): (ScreenRectangle, f64), pointer: PhysicalPoint) -> (Steering, PhysicalPoint) {
    let place = RingPlace { bounds, scale, shape, size: 1.0 };
    let press = RingPress { at: Duration::from_millis(PRESSED), pointer, front: FRONT, by_button: false };
    Steering::new(items, place, press, DOUBLE_CLICK)
}

fn held() -> Steering {
    opened(MAIN, 1.0, MIDDLE).0
}

pub(super) fn heard(input: RingInput, after: u64) -> RingHeard {
    RingHeard { at: Duration::from_millis(PRESSED + after), input }
}

fn tapped() -> Steering {
    let mut ring = held();
    assert_eq!(ring.hear(heard(RingInput::ShortcutReleased(Some(MIDDLE)), 100), FRONT), Answer::Redraw);
    ring
}

pub(super) fn mouse(ring: &mut Steering, event: MouseEvent) -> Answer {
    ring.on_mouse(Duration::from_millis(PRESSED + 500), event)
}

pub(super) fn click(ring: &mut Steering, button: MouseButton, position: PhysicalPoint) -> Answer {
    let modifiers = PointerModifiers::default();
    let pressed = MouseEvent::Pressed { button, position, modifiers, kind: PointerKind::Mouse, front: None };
    assert_eq!(mouse(ring, pressed), Answer::Nothing, "nothing happens before the button comes up");
    mouse(ring, MouseEvent::Released { button, position, modifiers })
}

#[test]
fn a_hold_runs_what_it_is_released_towards_and_cancels_on_the_hub() {
    let mut ring = held();
    assert_eq!(mouse(&mut ring, MouseEvent::Moved { position: at(960, 440) }), Answer::Redraw);
    assert_eq!(ring.aim(), Some(Aim::Slot(0)));
    assert!(matches!(ring.hear(heard(RingInput::ShortcutReleased(Some(at(1060, 540))), 600), FRONT), Answer::Run(choice) if choice.slot == 1));
    assert_eq!(held().hear(heard(RingInput::ShortcutReleased(Some(MIDDLE)), 600), FRONT), Answer::Close);
    assert_eq!(held().hear(heard(RingInput::ShortcutReleased(None), 600), FRONT), Answer::Close, "no pointer to judge by");
}

#[test]
fn a_tap_leaves_the_ring_open_for_a_click() {
    let mut ring = tapped();
    assert!(matches!(click(&mut ring, MouseButton::Left, at(960, 640)), Answer::Run(choice) if choice.slot == 2));
    assert_eq!(click(&mut tapped(), MouseButton::Left, at(970, 545)), Answer::Close, "the hub cancels");
}

#[test]
fn each_way_out_closes_and_picks_nothing() {
    let key = |key| tapped().hear(heard(RingInput::Key(key), 700), FRONT);
    assert_eq!(key(RingKey::Escape), Answer::Close);
    assert_eq!(key(RingKey::Backspace), Answer::Close);
    assert_eq!(tapped().hear(heard(RingInput::OtherKey, 700), FRONT), Answer::Close);
    assert_eq!(held().hear(heard(RingInput::Key(RingKey::Escape), 700), FRONT), Answer::Close, "held too");
    assert_eq!(tapped().press_again(Duration::from_millis(PRESSED + 700)), Answer::Close, "the shortcut again");
    assert_eq!(click(&mut tapped(), MouseButton::Right, at(960, 440)), Answer::Close);
    assert_eq!(mouse(&mut tapped(), MouseEvent::Exited), Answer::Close, "the pointer went to another screen");
    assert_eq!(mouse(&mut held(), MouseEvent::Exited), Answer::Nothing, "a hold waits for its release");
    assert!(held().left_behind(8) && held().left_behind(0), "any other window, Hexway's too, or none");
    assert!(!held().left_behind(FRONT));
}

#[test]
fn half_a_click_does_nothing() {
    let mut ring = tapped();
    let modifiers = PointerModifiers::default();
    let up = MouseEvent::Released { button: MouseButton::Left, position: at(960, 440), modifiers };
    assert_eq!(mouse(&mut ring, up), Answer::Nothing, "pressed before the ring opened");
    let down =
        MouseEvent::Pressed { button: MouseButton::Left, position: at(960, 440), modifiers, kind: PointerKind::Mouse, front: None };
    mouse(&mut ring, down);
    assert_eq!(mouse(&mut ring, MouseEvent::CaptureLost), Answer::Nothing);
    assert_eq!(mouse(&mut ring, up), Answer::Nothing);
    assert_eq!(click(&mut ring, MouseButton::Middle, at(960, 440)), Answer::Nothing);
}

#[test]
fn over_an_administrator_s_window_the_ring_stands_open_and_only_the_mouse_picks() {
    let mut ring = held();
    assert_eq!(ring.stand_open(), Answer::Redraw);
    assert!(ring.focus().is_none() && !ring.shows_numbers(), "no key would do what they say");
    assert_eq!(ring.hear(heard(RingInput::ShortcutReleased(Some(at(960, 200))), 1), FRONT), Answer::Nothing, "said though held");
    assert_eq!(ring.hear(heard(RingInput::Key(RingKey::Enter), 5), FRONT), Answer::Nothing);
    assert!(matches!(click(&mut ring, MouseButton::Left, at(960, 440)), Answer::Run(choice) if choice.slot == 0));
}

#[test]
fn a_hook_windows_refuses_leaves_the_ring_to_the_mouse() {
    let mut ring = held();
    mouse(&mut ring, MouseEvent::Moved { position: at(960, 440) });
    assert_eq!(ring.hear(heard(RingInput::Unheard, 900), FRONT), Answer::Redraw, "open, not run");
    assert!(matches!(click(&mut ring, MouseButton::Left, at(860, 540)), Answer::Run(choice) if choice.slot == 3));
    let mut ring = tapped();
    assert!(ring.shows_numbers());
    assert_eq!(ring.hear(heard(RingInput::Unheard, 900), FRONT), Answer::Redraw, "the numbers go");
    assert!(ring.focus().is_none() && !ring.shows_numbers());
}

#[test]
fn at_an_edge_the_ring_and_the_pointer_move_inwards_on_a_screen_of_any_place_and_scale() {
    let left = ScreenRectangle { left: -2560, top: -200, right: 0, bottom: 1240 };
    for (bounds, scale) in [(MAIN, 1.0), (left, 1.5), (left, 2.0)] {
        for corner in [at(bounds.left, bounds.top), at(bounds.right - 1, bounds.top), at(bounds.left, bounds.bottom - 1)] {
            let (ring, shift) = opened(bounds, scale, corner);
            let centre = pixels(ring.centre_in_window());
            assert_eq!(at(corner.x + shift.x - bounds.left, corner.y + shift.y - bounds.top), centre, "the pointer lands on it");
            assert!(centre.x > 0 && centre.x < bounds.width() && centre.y > 0 && centre.y < bounds.height());
        }
    }
    assert_eq!(opened(MAIN, 1.0, MIDDLE).1, at(0, 0), "with room round it, nothing moves");
}

#[test]
fn a_refused_pointer_move_aims_from_where_the_pointer_is() {
    let corner = at(0, 0);
    let (mut ring, shift) = opened(MAIN, 1.0, corner);
    ring.move_refused(shift);
    assert_eq!(ring.stand_open(), Answer::Redraw, "still a tap");
    assert_eq!(mouse(&mut ring, MouseEvent::Moved { position: at(0, 60) }), Answer::Redraw);
    assert_eq!(ring.aim(), Some(Aim::Slot(2)), "straight down");
    assert_eq!(click(&mut ring, MouseButton::Left, corner), Answer::Close, "where it was pressed is the hub");
}

#[test]
fn a_release_is_judged_by_where_the_pointer_was_as_it_happened() {
    let corner = at(0, 0);
    let release = |ring: &mut Steering, place, after| ring.hear(heard(RingInput::ShortcutReleased(Some(place)), after), FRONT);
    let opened_at_corner = || {
        let (mut ring, shift) = opened(MAIN, 1.0, corner);
        ring.pointer_jumped(PointerJump { at: Duration::from_millis(PRESSED + 40), from: corner, shift });
        (ring, at(shift.x, shift.y))
    };
    // Before the pointer was moved onto the ring, however late it is read.
    let (mut ring, _) = opened_at_corner();
    assert_eq!(release(&mut ring, corner, 30), Answer::Redraw, "a tap, not a flick into the corner");
    let (mut ring, _) = opened_at_corner();
    assert!(matches!(release(&mut ring, at(100, 0), 39), Answer::Run(choice) if choice.slot == 1), "a flick to the right");
    // After it.
    let (mut ring, centre) = opened_at_corner();
    assert!(matches!(release(&mut ring, at(centre.x, centre.y + 100), 600), Answer::Run(choice) if choice.slot == 2));
    // In the clock's same tick, by the end it is nearer to.
    for place in [corner, opened_at_corner().1] {
        assert_eq!(release(&mut opened_at_corner().0, place, 40), Answer::Redraw, "{place:?}");
    }
}

#[test]
fn a_shortcut_up_before_the_hook_is_a_tap_however_late_and_whatever_was_aimed() {
    let mut ring = held();
    mouse(&mut ring, MouseEvent::Moved { position: at(960, 440) });
    assert_eq!(ring.hear(heard(RingInput::ShortcutWasUp, 4_000), FRONT), Answer::Redraw);
    assert!(matches!(click(&mut ring, MouseButton::Left, at(960, 440)), Answer::Run(_)), "it stands open");
}

#[test]
fn over_another_window_than_at_the_press_a_release_picks_nothing() {
    let away = 8;
    for input in [RingInput::ShortcutReleased(Some(at(1060, 540))), RingInput::ShortcutWasUp] {
        assert_eq!(held().hear(heard(input, 600), away), Answer::Close, "{input:?}");
    }
}

#[test]
fn after_a_tap_the_top_item_has_the_focus_and_the_arrows_enter_and_digits_work() {
    let press = |ring: &mut Steering, key| ring.hear(heard(RingInput::Key(key), 700), FRONT);
    let mut ring = tapped();
    assert_eq!((ring.focus(), ring.shows_numbers(), ring.aim()), (Some(0), true, None));
    assert_eq!(press(&mut ring, RingKey::Right), Answer::Redraw);
    assert_eq!((ring.focus(), ring.aim()), (Some(1), None), "an outline, not an aim");
    assert!(matches!(press(&mut ring, RingKey::Enter), Answer::Run(choice) if choice.slot == 1));
    assert!(matches!(press(&mut tapped(), RingKey::Digit(3)), Answer::Run(choice) if choice.slot == 2));
    // The hook was late for a quick tap: its keys work all the same.
    let mut ring = held();
    ring.hear(heard(RingInput::ShortcutWasUp, 40), FRONT);
    assert_eq!((ring.focus(), ring.shows_numbers()), (Some(0), true));
}

#[test]
fn a_digit_does_nothing_while_no_number_is_drawn() {
    let digit = |ring: &mut Steering| ring.hear(heard(RingInput::Key(RingKey::Digit(2)), 700), FRONT);
    assert_eq!(digit(&mut held()), Answer::Nothing, "held");
    let mut ring = tapped();
    mouse(&mut ring, MouseEvent::Moved { position: at(960, 440) });
    assert_eq!(digit(&mut ring), Answer::Nothing, "the mouse took over");
    ring.hear(heard(RingInput::Key(RingKey::Down), 710), FRONT);
    assert!(matches!(digit(&mut ring), Answer::Run(choice) if choice.slot == 1), "the keys took over again");
}

#[test]
fn a_click_that_comes_up_on_another_screen_cancels() {
    let modifiers = PointerModifiers::default();
    for position in [at(-5, 540), at(1920, 540), at(960, -1), at(960, 1080)] {
        let mut ring = tapped();
        let button = MouseButton::Left;
        mouse(&mut ring, MouseEvent::Pressed { button, position: at(960, 440), modifiers, kind: PointerKind::Mouse, front: None });
        assert_eq!(mouse(&mut ring, MouseEvent::Released { button, position, modifiers }), Answer::Close, "{position:?}");
    }
}

#[test]
fn a_closed_ring_knows_the_buttons_still_down_on_it() {
    let mut ring = tapped();
    let modifiers = PointerModifiers::default();
    for button in [MouseButton::Left, MouseButton::Right] {
        mouse(&mut ring, MouseEvent::Pressed { button, position: MIDDLE, modifiers, kind: PointerKind::Mouse, front: None });
    }
    assert_eq!(ring.hear(heard(RingInput::Key(RingKey::Escape), 700), FRONT), Answer::Close);
    assert!(ring.button_down());
    let released = |button| MouseEvent::Released { button, position: MIDDLE, modifiers };
    let pressed = |button| MouseEvent::Pressed { button, position: MIDDLE, modifiers, kind: PointerKind::Mouse, front: None };
    assert!(!ring.buttons_changed(released(MouseButton::Left)) && ring.button_down(), "the other is down");
    assert!(ring.buttons_changed(pressed(MouseButton::Middle)), "one that goes down now is waited for too");
    assert!(!ring.buttons_changed(released(MouseButton::Right)) && ring.button_down());
    assert!(!ring.buttons_changed(released(MouseButton::Right)), "already up");
    assert!(!ring.buttons_changed(MouseEvent::Moved { position: MIDDLE }));
    assert!(ring.buttons_changed(released(MouseButton::Middle)) && !ring.button_down());
}

#[test]
fn two_picks_in_one_breath_run_one_item() {
    let mut ring = held();
    let up = heard(RingInput::ShortcutReleased(Some(at(960, 440))), 600);
    assert!(matches!(ring.hear(up, FRONT), Answer::Run(_)));
    assert_eq!(ring.hear(up, FRONT), Answer::Nothing);
    assert_eq!(click(&mut ring, MouseButton::Left, at(1060, 540)), Answer::Nothing);
}

#[test]
fn an_item_found_gone_while_the_ring_is_open_is_no_longer_picked() {
    let mut ring = held();
    let mut items = four_items();
    assert_eq!(ring.show(items.clone()), Shown::Same, "nothing changed, so nothing is drawn");
    items.slots[0] = Slot::Leaf(Leaf::Off);
    assert_eq!(ring.show(items.clone()), Shown::OutOfSight, "a slot's face says what shows");
    items.faces.first[1] = Some(ring_face("Renamed".to_owned(), None, None));
    assert_eq!(ring.show(items), Shown::InSight);
    assert_eq!(ring.hear(heard(RingInput::ShortcutReleased(Some(at(960, 440))), 600), FRONT), Answer::Close);
}
