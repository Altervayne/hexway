//! The keys the list can read and say: every fixed key worded in both
//! languages, the recorder unmoved by the keys Find by keys learned, each
//! new key read as itself, a key it cannot read said at once, the Windows
//! key chords found, the field taking a pressed chord, a recording that ends
//! Find, and the way to the list from the pages that hold a shortcut.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::entry::{row_id_of, words_of};
use super::keys::{Chord, Key};
use super::list_tests::{asking, shown, target_index};
use super::state::Find;
use super::status::{Tone, row_status};
use crate::config::BarStyle;
use crate::locale::{Catalog, TextKey};
use crate::shortcuts::{SURFACE_KEYS, TOOL_KEYS, key_by_id};
use crate::ui::copy::Phrase;
use crate::ui::settings::capture::{Capture, CaptureStep, ChordKey, ChordKeyEvent};
use crate::ui::settings::copy::{self, TABLE_WORDS};
use crate::ui::settings::outcome::{HotkeyTarget, SettingsAction};
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use crate::ui::settings::SettingsView;

fn press(code: ChordKey) -> ChordKeyEvent {
    ChordKeyEvent { key: code, control: false, alt: false, shift: false, windows: false, released: false }
}

fn finding() -> SettingsView {
    let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
    view.activate(Target::Button(RowId::ShortcutFind), Instant::now());
    view
}

#[test]
fn every_fixed_key_has_words_and_every_word_resolves_in_both_catalogs() {
    for def in TOOL_KEYS.iter().chain(SURFACE_KEYS.iter()) {
        assert!(TABLE_WORDS.iter().any(|words| words.id == def.id), "{} has no words", def.id);
    }
    let mut keys: Vec<TextKey> = Vec::new();
    for words in &TABLE_WORDS {
        assert!(key_by_id(words.id).is_some(), "{} words a key no table lists", words.id);
        keys.push(words.label);
        keys.extend(words.help);
    }
    keys.extend([
        copy::BUILT_INTO,
        copy::WIN_TAP,
        copy::WIN_NUMBER,
        copy::WIN_TRAY,
        copy::WIN_TASKBAR,
        copy::WIN_QUICK_LINK,
        copy::WIN_HELP,
        copy::STATE_WAITS_FOR_WINDOWS,
        copy::SHORTCUT_UNREAD,
        copy::SHORTCUT_SEARCH_FOCUSED,
        copy::SHORTCUT_SEE_ALL,
        copy::KEY_UP,
        copy::KEY_DOWN,
        copy::KEY_BACKSPACE,
    ]);
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for key in &keys {
            let text = catalog.text(*key);
            assert!(!text.is_empty() && text != key.key(), "{tag} {} does not resolve", key.key());
        }
    }
}

#[test]
fn the_keys_find_by_keys_learned_are_still_refused_by_the_recorder_as_they_were() {
    let refused = CaptureStep::Refused(Phrase::new(copy::ENDS_ON_A_KEY));
    for code in [
        ChordKey::Command,
        ChordKey::Other,
        ChordKey::Backspace,
        ChordKey::Up,
        ChordKey::Down,
        ChordKey::Left,
        ChordKey::Right,
        ChordKey::Plus,
        ChordKey::Minus,
        ChordKey::PrintScreen,
    ] {
        for event in [press(code), ChordKeyEvent { control: true, shift: true, ..press(code) }] {
            assert_eq!(Capture::new(RowId::StartHotkey).key(event), refused, "{code:?}");
        }
    }
}

#[test]
fn each_key_find_by_keys_reads_is_itself_and_backspace_is_not_enter() {
    let keys = [
        (ChordKey::Command, Key::Enter),
        (ChordKey::Backspace, Key::Backspace),
        (ChordKey::Up, Key::Up),
        (ChordKey::Down, Key::Down),
        (ChordKey::Left, Key::Left),
        (ChordKey::Right, Key::Right),
        (ChordKey::Plus, Key::Plus),
        (ChordKey::Minus, Key::Minus),
        (ChordKey::PrintScreen, Key::PrintScreen),
    ];
    for (code, expected) in keys {
        let mut view = finding();
        let found = view.on_chord_key(press(code));
        assert_eq!(found.action, SettingsAction::CaptureEnded, "{code:?}");
        let chord = Chord { control: false, alt: false, shift: false, windows: false, key: Some(expected) };
        assert_eq!(view.model.shortcuts.view.find, Find::Pressed(chord), "{code:?}");
    }
    let mut view = finding();
    view.on_chord_key(ChordKeyEvent { alt: true, ..press(ChordKey::Left) });
    assert_eq!(shown(&view.model, &view.model.shortcuts.view, Catalog::english()), ["Back"], "Alt+Left");
}

#[test]
fn a_key_find_by_keys_cannot_read_is_said_at_once_and_listening_goes_on() {
    let mut view = finding();
    let said = view.on_chord_key(press(ChordKey::Other));
    assert!(said.redraw && said.action == SettingsAction::None);
    assert!(view.model.shortcuts.view.unread && view.model.shortcuts.view.find == Find::Listening);
    view.on_chord_key(ChordKeyEvent { control: true, ..press(ChordKey::Letter(b'M')) });
    assert!(matches!(view.model.shortcuts.view.find, Find::Pressed(_)));
    assert!(!view.model.shortcuts.view.unread, "a key found clears the line");
}

#[test]
fn the_windows_key_chords_are_found_by_typing_and_by_pressing() {
    let model = model();
    let english = Catalog::english();
    let win = shown(&model, &asking("win"), english);
    for label in ["Open Hexway's Start", "Open or cycle the bar's app buttons", "Show the tray's icons", "Windows section of Start", "Quick Link menu"] {
        assert!(win.contains(&label.to_owned()), "{label} in {win:?}");
    }
    assert_eq!(shown(&model, &asking("win b"), english), ["Show the tray's icons"]);
    assert_eq!(shown(&model, &asking("windows+5"), english), ["Open or cycle the bar's app buttons"]);
    let mut view = finding();
    view.on_chord_key(ChordKeyEvent { windows: true, ..press(ChordKey::Letter(b'T')) });
    assert_eq!(shown(&view.model, &view.model.shortcuts.view, english), ["Windows section of Start"]);
}

#[test]
fn a_fixed_key_without_help_says_it_is_built_in_and_two_say_more() {
    let model = model();
    let english = Catalog::english();
    let help_of = |id: &str| {
        let at = super::list_tests::index_of(&model.shortcuts.lines, |line| {
            matches!(line.source, super::line::LineSource::Table(key) if key == id)
        });
        words_of(&model, row_id_of(&model, at), english).1
    };
    assert_eq!(help_of("start.back"), "Built into Hexway.");
    assert_eq!(help_of("tool.cancel"), "Also right-click and Alt+F4. A drag is dropped first.");
    assert_eq!(help_of("tool.zoom"), "Only while the loupe shows.");
    assert_eq!(help_of("settings.find"), "In Settings.");
}

#[test]
fn the_focused_field_takes_a_pressed_chord_as_find_by_keys_does_and_only_then() {
    let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
    let chord = ChordKeyEvent { control: true, alt: true, ..press(ChordKey::Letter(b'M')) };
    assert!(!view.field_chord(chord).redraw, "no field, no chord");
    view.begin_field(Some(RowId::ShortcutSearch));
    assert!(view.field_chord(chord).redraw);
    assert!(matches!(view.model.shortcuts.view.find, Find::Pressed(_)));
    assert_eq!(view.model.shortcuts.view.query, "Ctrl+Alt+M");
    assert_eq!(view.field.as_ref().map(|field| field.edit.text().to_owned()).as_deref(), Some("Ctrl+Alt+M"));
}

#[test]
fn recording_a_shortcut_ends_find_by_keys() {
    let mut view = finding();
    assert_eq!(view.model.shortcuts.view.find, Find::Listening);
    let started = view.activate(Target::HotkeyChange(RowId::StartHotkey), Instant::now());
    assert_eq!(started.action, SettingsAction::CaptureStarted);
    assert_eq!(view.model.shortcuts.view.find, Find::Idle);
    assert_eq!(view.capture.map(|capture| capture.row), Some(RowId::StartHotkey));
    let at = target_index(&view.model.shortcuts.lines, &HotkeyTarget::Start);
    assert_eq!(row_id_of(&view.model, at), RowId::StartHotkey);
}

#[test]
fn the_pages_that_hold_a_shortcut_lead_to_the_list_and_the_list_scrolls_to_its_row() {
    let model = model();
    let english = Catalog::english();
    let link = |id, page| row_status(&model, id, page, english).map(|status| (status.tone, status.text));
    let see_all = Some((Tone::Link, "See all shortcuts".to_owned()));
    assert_eq!(link(RowId::StartHotkey, Page::Start), see_all);
    assert_eq!(link(RowId::PutBackHotkey, Page::Hives), see_all);
    assert_eq!(link(RowId::RingHotkey, Page::QuickRing), see_all);
    assert_eq!(link(RowId::PickHotkey, Page::ScreenTools), see_all);
    assert_eq!(link(RowId::MeasureHotkey, Page::ScreenTools), see_all);
    assert_eq!(link(RowId::QuietHotkey, Page::QuickSettings), None);
    assert_eq!(link(RowId::StartHotkey, Page::Keyboard), None, "on the list itself it says the shortcut's state");
    let mut without = model.clone();
    without.shortcuts.lines.retain(|line| line.target() != Some(&HotkeyTarget::Measure));
    let missing = row_status(&without, RowId::MeasureHotkey, Page::ScreenTools, english);
    assert!(missing.is_none(), "a module not added has no line to lead to");
    let mut view = SettingsView::new(model, BarStyle::Premium, english);
    view.go_to(Page::Start);
    view.model.shortcuts.view.query = "zzz".to_owned();
    view.activate(Target::Link(RowId::StartHotkey, Page::Keyboard), Instant::now());
    assert_eq!(view.page, Page::Keyboard);
    assert_eq!(view.pending_row, Some(RowId::StartHotkey));
    assert!(view.model.shortcuts.view.query.is_empty(), "the whole list shows");
}
