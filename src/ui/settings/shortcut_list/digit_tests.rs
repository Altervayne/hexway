//! The three keys Hexspan finds by their place on the top row: their chips
//! read the layout's legend or the word for the row, never an empty cap, and
//! the digit a person types or presses for a place finds them.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::keys::{Chord, chord_words};
use super::line::ListGroup;
use super::list_tests::{asking, keyboard, shown};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::shortcuts::{Combo, KeyRef};
use crate::ui::settings::capture::{ChordKey, ChordKeyEvent};
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use crate::ui::settings::SettingsView;

const MODES: [(u8, &str); 3] = [(b'1', "Spacing mode"), (b'2', "Line mode"), (b'3', "Box mode")];

#[test]
fn a_key_by_place_has_a_chip_that_says_something() {
    let english = Catalog::english();
    for (digit, _) in MODES {
        let combo = Combo::by_place(KeyRef::Digit(digit - b'0'));
        let words = chord_words(&Chord::of_combo(&combo), english);
        assert_eq!(words, ["Top row"], "no layout is asked in a test, so the word stands");
    }
}

#[test]
fn the_digit_typed_for_a_place_finds_its_mode() {
    let model = model();
    let english = Catalog::english();
    for (digit, label) in MODES {
        let query = char::from(digit).to_string();
        let found = shown(&model, &asking(&query), english);
        assert!(found.contains(&label.to_owned()), "{query} finds {label}: {found:?}");
        let other = MODES.iter().find(|(other, _)| *other != digit).expect("another mode").1;
        assert!(!found.contains(&other.to_owned()), "{query} does not find {other}");
    }
}

#[test]
fn the_digit_pressed_in_find_by_keys_finds_its_mode() {
    let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
    view.activate(Target::Button(RowId::ShortcutFind), Instant::now());
    let pressed = ChordKeyEvent {
        key: ChordKey::Digit(b'1'),
        control: false,
        alt: false,
        shift: false,
        windows: false,
        released: false,
    };
    view.on_chord_key(pressed);
    let found = shown(&view.model, &view.model.shortcuts.view, Catalog::english());
    assert!(found.contains(&"Spacing mode".to_owned()), "{found:?}");
}

#[test]
fn a_tool_bars_link_opens_the_keyboard_page_at_that_tools_shortcut() {
    for (tool, row) in [(ListGroup::Hexspan, RowId::MeasureHotkey), (ListGroup::Hexpick, RowId::PickHotkey)] {
        let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
        view.model.shortcuts.view.query = "zzz".to_owned();
        view.go_to_tool_shortcuts(tool);
        assert_eq!(view.page, Page::Keyboard);
        assert_eq!(view.pending_row, Some(row), "the page scrolls to the tool's own row");
        assert!(view.model.shortcuts.view.query.is_empty(), "the whole list shows");
        let laid = keyboard(&view.model, Catalog::english());
        assert!(laid.row(row).is_some(), "the row is on the page, in its tool's group");
    }
}
