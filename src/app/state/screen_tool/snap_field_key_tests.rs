//! The keys of the countdown menu's field: digits, Backspace, Enter, Esc and a
//! value over 30, and the field closed with its menu.

// -- Crate Imports --
use super::snap_input::{FieldAnswer, field_key};
use crate::platform::{Key, KeyEvent, KeyModifiers};
use crate::screen_tools::{SnapKind, SnapMode, SnapOffer, SnapTool};

fn pressed(key: Key) -> KeyEvent {
    KeyEvent::Pressed { key, modifiers: KeyModifiers::default(), repeat: false }
}

fn open_field() -> SnapTool {
    let mut tool = SnapTool::new(SnapKind::Video, SnapMode::Region, SnapOffer { screens: 1, text: true, video: true }, 0)
        .with_held_area();
    tool.toggle_countdown_menu();
    let others = tool.countdowns().len();
    assert!(tool.choose_countdown(others));
    tool
}

fn typed(tool: &mut SnapTool, text: &str) {
    for digit in text.chars() {
        field_key(tool, KeyEvent::Character(digit)).expect("the field takes a digit");
    }
}

#[test]
fn a_closed_field_takes_no_key_and_esc_is_never_its_own() {
    let mut closed = SnapTool::new(SnapKind::Video, SnapMode::Region, SnapOffer { screens: 1, text: true, video: true }, 0);
    assert_eq!(field_key(&mut closed, KeyEvent::Character('1')), None);
    assert_eq!(field_key(&mut closed, pressed(Key::Enter)), None, "Enter records as before");
    let mut open = open_field();
    assert_eq!(field_key(&mut open, pressed(Key::Escape)), None, "Esc goes on to let go of the menu");
}

#[test]
fn digits_backspace_and_enter_edit_and_set_the_value() {
    let mut tool = open_field();
    typed(&mut tool, "12");
    assert_eq!(tool.countdown_edit().as_deref(), Some("12"));
    assert_eq!(field_key(&mut tool, KeyEvent::Character('3')), Some(FieldAnswer { changed: false, set: None }), "two digits at most");
    assert_eq!(field_key(&mut tool, pressed(Key::Backspace)), Some(FieldAnswer { changed: true, set: None }));
    assert_eq!(field_key(&mut tool, pressed(Key::Digit(2))), Some(FieldAnswer { changed: false, set: None }), "no mode changes");
    assert_eq!(field_key(&mut tool, pressed(Key::Enter)), Some(FieldAnswer { changed: true, set: Some(1) }));
    assert_eq!(field_key(&mut tool, KeyEvent::Character('1')), None, "the field is closed");
}

#[test]
fn a_value_over_30_is_refused_and_30_is_taken() {
    let mut tool = open_field();
    typed(&mut tool, "31");
    assert_eq!(field_key(&mut tool, pressed(Key::Enter)), Some(FieldAnswer { changed: false, set: None }), "swallowed, nothing set");
    assert_eq!(tool.countdown_edit().as_deref(), Some("31"));
    field_key(&mut tool, pressed(Key::Backspace));
    field_key(&mut tool, KeyEvent::Character('0'));
    assert_eq!(field_key(&mut tool, pressed(Key::Enter)), Some(FieldAnswer { changed: true, set: Some(30) }));
}
