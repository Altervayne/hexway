//! Find by keys reading a pressed chord and nothing else, a routine's
//! shortcut recorded through the settings' own capture, and the Settings
//! window answering each key it is listed with.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::entry::row_id_of;
use super::keys::{Chord, Key};
use super::layout::ListBlock;
use super::list_tests::{keyboard, morning_on_alt, pieces, shown, target_index};
use super::state::{Find, ListState};
use crate::config::{BarStyle, HotkeyChord, HotkeyKey};
use crate::locale::Catalog;
use crate::shortcuts::{SURFACE_KEYS, Scope, Surface};
use crate::ui::settings::capture::{ChordKey, ChordKeyEvent};
use crate::ui::settings::outcome::{HotkeyTarget, SettingsAction};
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use crate::ui::settings::SettingsView;
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

fn key(code: ChordKey, control: bool, alt: bool, shift: bool) -> ChordKeyEvent {
    ChordKeyEvent { key: code, control, alt, shift, windows: false, released: false }
}

fn note(view: &SettingsView) -> Option<(String, Option<String>)> {
    pieces(&keyboard(&view.model, Catalog::english())).into_iter().find_map(|piece| match piece {
        ListBlock::Note { text, detail, .. } => Some((text.clone(), detail.clone())),
        _ => None,
    })
}

#[test]
fn find_by_keys_only_reads_the_chord_pressed() {
    let mut view = SettingsView::new(morning_on_alt(), BarStyle::Premium, Catalog::english());
    let started = view.activate(Target::Button(RowId::ShortcutFind), Instant::now());
    assert_eq!(started.action, SettingsAction::CaptureStarted);
    assert_eq!(view.model.shortcuts.view.find, Find::Listening);
    let waiting = view.on_chord_key(key(ChordKey::Modifier, true, false, false));
    assert!(!waiting.redraw && waiting.action == SettingsAction::None, "a lone modifier is waited out");
    let mut released = key(ChordKey::Letter(b'M'), true, true, false);
    released.released = true;
    assert!(!view.on_chord_key(released).redraw, "a key coming up is not a press");
    let found = view.on_chord_key(key(ChordKey::Letter(b'M'), true, true, false));
    assert_eq!(found.action, SettingsAction::CaptureEnded, "nothing is recorded, refused or registered");
    let pressed = Chord { control: true, alt: true, shift: false, windows: false, key: Some(Key::Letter(b'M')) };
    assert_eq!(view.model.shortcuts.view.find, Find::Pressed(pressed));
    assert_eq!(view.model.shortcuts.view.query, "Ctrl+Alt+M");
    assert!(view.capture.is_none());
    assert_eq!(shown(&view.model, &view.model.shortcuts.view, Catalog::english()), ["Morning"]);
    assert_eq!(note(&view), Some(("Showing what uses Ctrl+Alt+M.".to_owned(), None)));
    view.activate(Target::Button(RowId::ShortcutClear), Instant::now());
    assert_eq!(view.model.shortcuts.view, ListState::default());
}

#[test]
fn find_by_keys_reads_keys_the_recording_would_refuse_and_says_when_nothing_uses_them() {
    let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
    for refused in [key(ChordKey::Function(12), false, false, false), key(ChordKey::Function(4), false, true, false)] {
        view.activate(Target::Button(RowId::ShortcutFind), Instant::now());
        let found = view.on_chord_key(refused);
        assert_eq!(found.action, SettingsAction::CaptureEnded);
        assert!(matches!(view.model.shortcuts.view.find, Find::Pressed(_)), "no refusal is said");
        assert!(view.note.is_none());
    }
    let other_apps = Some("Other apps cannot be checked.".to_owned());
    assert_eq!(note(&view), Some(("Nothing in Hexway uses Alt+F4.".to_owned(), other_apps)));
    view.activate(Target::Button(RowId::ShortcutFind), Instant::now());
    let stopped = view.on_chord_key(key(ChordKey::Escape, false, false, false));
    assert_eq!(stopped.action, SettingsAction::CaptureEnded);
    assert_eq!(view.model.shortcuts.view.find, Find::Idle, "Esc alone stops with nothing found");
    view.activate(Target::Button(RowId::ShortcutFind), Instant::now());
    view.go_to(Page::Bar);
    view.go_back();
    view.forget_finding_without_capture();
    assert_eq!(view.model.shortcuts.view.find, Find::Idle, "a recording that is gone stops listening");
}

#[test]
fn a_hexway_hotkey_pressed_while_finding_is_found_as_a_chord() {
    let mut view = SettingsView::new(morning_on_alt(), BarStyle::Premium, Catalog::english());
    view.activate(Target::Button(RowId::ShortcutFind), Instant::now());
    let alt = HotkeyChord { control: true, alt: true, shift: false, key: HotkeyKey::Letter(b'M') };
    let heard = view.chord_held(alt);
    assert_eq!(heard.action, SettingsAction::CaptureEnded, "it is not recorded for any row");
    assert_eq!(shown(&view.model, &view.model.shortcuts.view, Catalog::english()), ["Morning"]);
}

#[test]
fn a_routine_s_shortcut_is_recorded_through_the_settings_own_capture() {
    let model = model();
    let at = target_index(&model.shortcuts.lines, &HotkeyTarget::Routine("morning".to_owned()));
    let id = row_id_of(&model, at);
    assert_eq!(id, RowId::Shortcut(at));
    let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
    let started = view.activate(Target::HotkeyChange(id), Instant::now());
    assert_eq!(started.action, SettingsAction::CaptureStarted);
    let wanted = HotkeyChord { control: true, alt: false, shift: true, key: HotkeyKey::Letter(b'N') };
    let recorded = view.chord_held(wanted);
    let target = HotkeyTarget::Routine("morning".to_owned());
    assert_eq!(recorded.action, SettingsAction::Chord { target: target.clone(), chord: wanted });
    let cleared = view.activate(Target::HotkeyClear(id), Instant::now());
    assert_eq!(cleared.action, SettingsAction::ClearHotkey(target));
}

#[test]
fn the_settings_window_answers_each_key_it_is_listed_with() {
    let press = |key, control, alt| StartKeyEvent::Pressed {
        key,
        modifiers: StartModifiers { shift: false, control, alt },
        repeat: false,
    };
    let keys = [
        ("settings.find", press(StartKey::Find, true, false)),
        ("settings.undo", press(StartKey::Undo, true, false)),
        ("settings.redo", press(StartKey::Redo, true, false)),
        ("settings.back", press(StartKey::Left, false, true)),
        ("settings.forward", press(StartKey::Right, false, true)),
    ];
    let listed: Vec<&str> =
        SURFACE_KEYS.iter().filter(|def| def.scope == Scope::Surface(Surface::Settings)).map(|def| def.id).collect();
    assert_eq!(listed, keys.map(|(id, _)| id), "every listed key is tried");
    for (id, event) in keys {
        let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
        view.go_to(Page::Colours);
        view.go_to(Page::Bar);
        if id == "settings.forward" {
            view.go_back();
        }
        let outcome = view.on_key(event, Instant::now());
        assert!(outcome.redraw || outcome.action != SettingsAction::None, "{id} does nothing");
    }
}
