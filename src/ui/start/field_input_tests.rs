//! Start's fields as text boxes: the query and a rename's field take the
//! selection keys, Copy and Cut hand their text to the application, Paste
//! asks for the clipboard, and a press on the query's text places its caret.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::start_tests::opened;
use super::{StartAction, StartButton, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent, Target};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::controls::FieldLayout;

fn chord(key: StartKey, control: bool, shift: bool) -> StartKeyEvent {
    StartKeyEvent::Pressed {
        key,
        modifiers: StartModifiers {
            control,
            shift,
            alt: false,
        },
        repeat: false,
    }
}

fn typed(start: &mut super::Start, text: &str) {
    for character in text.chars() {
        start.on_key(StartKeyEvent::Character(character));
    }
}

#[test]
fn the_query_selects_by_word_and_copies_and_cuts_its_selection() {
    let mut start = opened(Vec::new());
    typed(&mut start, "hexway bar");
    start.on_key(chord(StartKey::Left, true, true));
    assert_eq!(start.query.selected_text(), "bar");
    let copied = start.on_key(chord(StartKey::Copy, true, false));
    assert_eq!(copied.action, StartAction::CopyText("bar".to_owned()));
    assert_eq!(start.query.text(), "hexway bar");
    let cut = start.on_key(chord(StartKey::Cut, true, false));
    assert_eq!(cut.action, StartAction::CopyText("bar".to_owned()));
    assert_eq!(start.query.text(), "hexway ");
    assert_eq!(start.on_key(chord(StartKey::Paste, true, false)).action, StartAction::Paste);
    start.paste("dock");
    assert_eq!(start.query.text(), "hexway dock");
}

#[test]
fn a_press_on_the_query_places_the_caret_and_a_drag_selects() {
    let mut start = opened(Vec::new());
    typed(&mut start, "abcd");
    let row = LogicalRect {
        left: 48.0,
        top: 0.0,
        right: 400.0,
        bottom: 56.0,
    };
    start.hits.push((row, Target::Query));
    start.fields.query = Some(FieldLayout::new(row, 48.0, &[0.0, 10.0, 20.0, 30.0, 40.0]));
    let at = |x: f32| LogicalPoint { x, y: 20.0 };
    let modifiers = StartModifiers::default();
    let now = Instant::now();
    let pressed = StartPointerEvent::Pressed {
        position: at(69.0),
        button: StartButton::Primary,
        modifiers,
        touch: false,
    };
    assert!(start.on_pointer_at(pressed, now).redraw);
    assert_eq!((start.query.caret(), start.query.selection()), (2, None));
    start.on_pointer_at(StartPointerEvent::Moved { position: at(87.0) }, now);
    assert_eq!(start.query.selected_text(), "cd");
    let released = StartPointerEvent::Released {
        position: at(87.0),
        button: StartButton::Primary,
        modifiers,
    };
    start.on_pointer_at(released, now);
    assert_eq!(start.query.text(), "abcd", "a press never changes the text");
}

#[test]
fn while_results_show_ctrl_z_and_ctrl_y_take_the_query_s_typing_never_the_layout() {
    let mut start = opened(Vec::new());
    typed(&mut start, "abc");
    let undone = start.on_key(chord(StartKey::Undo, true, false));
    assert_eq!(undone.action, StartAction::None);
    assert_eq!(start.query.text(), "ab");
    let redone = start.on_key(chord(StartKey::Redo, true, false));
    assert_eq!(redone.action, StartAction::None);
    assert_eq!(start.query.text(), "abc");
    start.query.clear();
    assert_eq!(start.on_key(chord(StartKey::Undo, true, false)).action, StartAction::Undo, "Home's history again");
}

#[test]
fn a_paste_is_one_line_and_the_account_keeps_its_first() {
    let mut start = opened(Vec::new());
    start.paste("north\r\nstar\n");
    assert_eq!(start.query.text(), "north star");
    start.query.clear();
    start.begin_account_name(true);
    start.paste("Lena\r\nsomeone@example.com");
    let field = start.arrange.name.as_ref().expect("the field stays open");
    assert_eq!(field.text.text(), "Lena");
}

#[test]
fn a_rename_field_undoes_its_own_typing_and_asks_for_the_clipboard() {
    let mut start = opened(Vec::new());
    start.begin_account_name(true);
    typed(&mut start, "Flo");
    start.on_key(chord(StartKey::Undo, true, false));
    let field = start.arrange.name.as_ref().expect("the field stays open");
    assert_eq!(field.text.text(), "Fl");
    assert_eq!(start.on_key(chord(StartKey::Paste, true, false)).action, StartAction::Paste);
    start.on_key(chord(StartKey::Home, false, true));
    let copied = start.on_key(chord(StartKey::Copy, true, false));
    assert_eq!(copied.action, StartAction::CopyText("Fl".to_owned()));
}

/// A right-click at `at`: the press and the release.
fn right_click(start: &mut super::Start, at: LogicalPoint) {
    let modifiers = StartModifiers::default();
    let now = Instant::now();
    start.on_pointer_at(StartPointerEvent::Pressed { position: at, button: StartButton::Secondary, modifiers, touch: false }, now);
    start.on_pointer_at(StartPointerEvent::Released { position: at, button: StartButton::Secondary, modifiers }, now);
}

#[test]
fn a_right_click_on_the_query_or_the_name_field_opens_its_menu_there_and_keeps_the_selection() {
    let row = LogicalRect {
        left: 48.0,
        top: 0.0,
        right: 400.0,
        bottom: 56.0,
    };
    let at = LogicalPoint { x: 120.0, y: 20.0 };
    let mut start = opened(Vec::new());
    typed(&mut start, "hexway bar");
    start.on_key(chord(StartKey::Left, true, true));
    start.hits.push((row, Target::Query));
    right_click(&mut start, at);
    let menu = start.arrange.menu.as_ref().expect("the query's menu opens");
    assert!(menu.field.is_some());
    assert_eq!(menu.anchor, at, "at the pointer");
    assert_eq!(start.query.selected_text(), "bar", "the selection is kept");

    let mut naming = opened(Vec::new());
    naming.begin_account_name(true);
    typed(&mut naming, "Flo");
    naming.on_key(chord(StartKey::Left, false, true));
    naming.hits.push((row, Target::NameField));
    right_click(&mut naming, at);
    assert!(naming.arrange.menu.as_ref().is_some_and(|menu| menu.field.is_some()), "the name field's menu opens");
    let field = naming.arrange.name.as_ref().expect("the field stays open");
    assert_eq!(field.text.selected_text(), "o");
}
