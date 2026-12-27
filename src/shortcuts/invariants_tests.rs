//! The tables' invariants: ids are unique, the global order is the one that
//! settles a clash, each rebindable default and lock is the one the settings
//! code applies, a global chord is never bare and the one bare global key is
//! Print Screen's switch, and no tool hears one key for two shortcuts.

// -- Crate Imports --
use super::def::{Combo, Owner, Switch};
use super::tools::PointerKey;
use super::{
    Binding, GLOBALS, GlobalShortcut, KeyFile, KeyRef, POINTER_KEYS, Pointer, Rebindable, SURFACE_KEYS, Scope,
    ShortcutDef, TOOL_KEYS, ToolScope, key_by_id,
};
use crate::config::{
    ConfigFile, EffectiveSettings, HexpickKey, HexpickSettings, HexsnapKey, HexsnapSettings, HotkeyKey, HotkeySetting,
    ScreenFacts, SettingKey, ThemeRules, reload_config_file, resolve, store_from_text,
};
use crate::screen_tools::Mode;

const SCREENS: [ScreenFacts<'static>; 1] = [ScreenFacts {
    device_name: r"\\.\DISPLAY1",
    is_main: true,
    is_primary: true,
    bar: None,
}];

fn settings_under(config_file: &ConfigFile) -> EffectiveSettings {
    resolve(store_from_text("").look(), config_file, &SCREENS, ThemeRules::UNCHECKED).settings
}

fn rebindable(def: &ShortcutDef) -> Rebindable {
    match def.binding {
        Binding::Rebindable(rebindable) => rebindable,
        Binding::Fixed => panic!("{} is a global shortcut with fixed keys", def.id),
        Binding::Switch(_) => panic!("{} is a switch, not a chord", def.id),
    }
}

fn row(shortcut: GlobalShortcut) -> &'static ShortcutDef {
    &GLOBALS.iter().find(|row| row.shortcut == shortcut).expect("every global shortcut has a row").def
}

fn global(shortcut: GlobalShortcut) -> Rebindable {
    rebindable(row(shortcut))
}

fn switch(shortcut: GlobalShortcut) -> Switch {
    match row(shortcut).binding {
        Binding::Switch(switch) => switch,
        _ => panic!("{} is not a switch", row(shortcut).id),
    }
}

/// Whether some tool hears both scopes: `Both` is Hexspan and Hexpick, never
/// Hexsnap.
fn heard_by_one_tool(first: ToolScope, second: ToolScope) -> bool {
    let tools = |scope: ToolScope| match scope {
        ToolScope::Span => [true, false, false],
        ToolScope::Pick => [false, true, false],
        ToolScope::Both => [true, true, false],
        ToolScope::Snap => [false, false, true],
    };
    tools(first).iter().zip(tools(second)).any(|(one, other)| *one && other)
}

#[test]
fn every_id_is_unique_across_the_tables() {
    let ids: Vec<&str> = GLOBALS
        .iter()
        .map(|row| row.def.id)
        .chain(TOOL_KEYS.iter().map(|def| def.id))
        .chain(SURFACE_KEYS.iter().map(|def| def.id))
        .chain(POINTER_KEYS.iter().map(|key| key.id))
        .collect();
    for (index, id) in ids.iter().enumerate() {
        assert!(!ids[index + 1..].contains(id), "{id} is used twice");
    }
}

#[test]
fn the_globals_run_in_the_order_that_settles_a_clash() {
    let order: Vec<GlobalShortcut> = GLOBALS.iter().map(|row| row.shortcut).collect();
    assert_eq!(
        order,
        [
            GlobalShortcut::Start,
            GlobalShortcut::PutBack,
            GlobalShortcut::Quiet,
            GlobalShortcut::Tray,
            GlobalShortcut::History,
            GlobalShortcut::QuickRing,
            GlobalShortcut::Measure,
            GlobalShortcut::Pick,
            GlobalShortcut::Capture,
            GlobalShortcut::Snap,
            GlobalShortcut::Clipboard,
            GlobalShortcut::Hive,
            GlobalShortcut::Routine,
            GlobalShortcut::DockStep,
        ]
    );
}

#[test]
fn a_global_is_a_chord_kept_in_a_file_or_print_screens_switch_and_a_tool_key_is_fixed() {
    for row in &GLOBALS {
        assert_eq!(row.def.scope, Scope::Global, "{}", row.def.id);
        assert!(row.def.hint.is_none(), "{}", row.def.id);
        if row.shortcut == GlobalShortcut::Snap {
            switch(row.shortcut);
            assert_eq!(row.def.keys, [Combo::bare(KeyRef::PrintScreen)], "{}: Print Screen alone", row.def.id);
        } else {
            assert!(row.def.keys.is_empty(), "{}: its chord is its setting", row.def.id);
            rebindable(&row.def);
        }
    }
    for def in &TOOL_KEYS {
        assert!(matches!(def.scope, Scope::Tool(_)), "{}", def.id);
        assert_eq!(def.binding, Binding::Fixed, "{}", def.id);
        assert!(!def.keys.is_empty(), "{} answers no key", def.id);
    }
}

#[test]
fn each_default_is_the_one_the_settings_code_applies() {
    let settings = settings_under(&ConfigFile::default());
    assert_eq!(global(GlobalShortcut::Start).default, settings.start_hotkey);
    assert_eq!(global(GlobalShortcut::PutBack).default, settings.hives.put_back_hotkey);
    assert_eq!(global(GlobalShortcut::Quiet).default, settings.quiet.hotkey);
    assert_eq!(global(GlobalShortcut::Tray).default, settings.tray.hotkey);
    assert_eq!(global(GlobalShortcut::History).default, settings.history.hotkey);
    assert_eq!(global(GlobalShortcut::History).default, HotkeySetting::Off, "no default binding");
    assert_eq!(global(GlobalShortcut::QuickRing).default, settings.ring.hotkey);
    assert_eq!(global(GlobalShortcut::QuickRing).default, HotkeySetting::Off, "no default binding");
    assert_eq!(global(GlobalShortcut::DockStep).default, settings.dock.step_hotkey);
    let hexpick = HexpickSettings::default();
    assert_eq!(global(GlobalShortcut::Measure).default, hexpick.ruler.hotkey);
    assert_eq!(global(GlobalShortcut::Pick).default, hexpick.picker.hotkey);
    let written = |key: HexpickKey| HotkeySetting::parse(key.default_text()).expect("the default reads");
    assert_eq!(global(GlobalShortcut::Measure).default, written(HexpickKey::RulerHotkey));
    assert_eq!(global(GlobalShortcut::Pick).default, written(HexpickKey::PickerHotkey));
    assert_eq!(global(GlobalShortcut::Hive).default, HotkeySetting::Off);
    assert_eq!(global(GlobalShortcut::Routine).default, HotkeySetting::Off);
    let capture = global(GlobalShortcut::Capture).default;
    assert_eq!(capture, HexsnapSettings::default().capture.hotkey);
    assert_eq!(Ok(capture), HotkeySetting::parse(HexsnapKey::Hotkey.default_text()), "Hexsnap's file writes it so");
    let print_screen = switch(GlobalShortcut::Snap).default;
    assert!(!print_screen, "Print Screen stays Windows' until the switch is turned on");
    assert_eq!(print_screen, HexsnapSettings::default().capture.print_screen);
    assert_eq!(print_screen.to_string(), HexsnapKey::PrintScreen.default_text());
}

#[test]
fn a_global_default_is_never_a_bare_key() {
    for row in GLOBALS.iter().filter(|row| row.shortcut != GlobalShortcut::Snap) {
        let HotkeySetting::Chord(chord) = rebindable(&row.def).default else {
            continue;
        };
        let function_key = matches!(chord.key, HotkeyKey::Function(_));
        assert!(chord.control || chord.alt || function_key, "{} needs Ctrl, Alt or an F key", row.def.id);
        let text = HotkeySetting::Chord(chord).canonical_text();
        assert_eq!(HotkeySetting::parse(&text), Ok(HotkeySetting::Chord(chord)), "{} reads back", row.def.id);
    }
}

#[test]
fn only_the_seven_config_ini_can_set_are_locked_and_each_by_its_own_key() {
    let config_file = reload_config_file(Some(
        b"[start]\nhotkey = ctrl+alt+f1\n[hives]\nput_back_hotkey = ctrl+alt+f2\n\
          [quiet]\nhotkey = ctrl+alt+f3\n[tray]\nhotkey = ctrl+alt+f4\n[history]\nhotkey = ctrl+alt+f5\n\
          [quick_ring]\nhotkey = ctrl+alt+f6\n[dock]\nstep_hotkey = ctrl+alt+f7\n",
    ))
    .expect("the file reads");
    let settings = settings_under(&config_file);
    let chords = GLOBALS.iter().filter(|row| !matches!(row.def.binding, Binding::Switch(_)));
    let locks: Vec<SettingKey> = chords.filter_map(|row| rebindable(&row.def).lock).collect();
    assert_eq!(
        locks,
        [
            SettingKey::StartHotkey,
            SettingKey::HivePutBackHotkey,
            SettingKey::QuietHotkey,
            SettingKey::TrayHotkey,
            SettingKey::HistoryHotkey,
            SettingKey::RingHotkey,
            SettingKey::StepHotkey
        ]
    );
    for key in locks {
        assert!(settings.is_locked(key), "config.ini locks {key:?}");
        assert!(!settings_under(&ConfigFile::default()).is_locked(key), "nothing locks {key:?} without config.ini");
    }
}

#[test]
fn each_screen_tool_s_chord_is_kept_in_its_module_s_file_and_the_rest_in_hexways() {
    for row in &GLOBALS {
        let (expected, file) = match row.shortcut {
            GlobalShortcut::Measure => {
                assert_eq!((row.def.id, row.def.owner), ("hexspan.measure", Owner::Hexspan), "Hexspan's own");
                (KeyFile::Hexspan, rebindable(&row.def).file)
            }
            GlobalShortcut::Pick => (KeyFile::Hexpick, rebindable(&row.def).file),
            GlobalShortcut::Capture => (KeyFile::Hexsnap, rebindable(&row.def).file),
            GlobalShortcut::Snap => (KeyFile::Hexsnap, switch(row.shortcut).file),
            GlobalShortcut::Clipboard => (KeyFile::Hexboard, rebindable(&row.def).file),
            _ => (KeyFile::Hexway, rebindable(&row.def).file),
        };
        assert_eq!(file, expected, "{}", row.def.id);
    }
}

#[test]
fn no_tool_hears_one_key_for_two_shortcuts() {
    for (index, first) in TOOL_KEYS.iter().enumerate() {
        for second in &TOOL_KEYS[index + 1..] {
            let (Scope::Tool(first_scope), Scope::Tool(second_scope)) = (first.scope, second.scope) else {
                unreachable!("tool keys are tool-scoped");
            };
            if !heard_by_one_tool(first_scope, second_scope) {
                continue;
            }
            for combo in first.keys {
                assert!(!second.keys.contains(combo), "{} and {} share {combo:?}", first.id, second.id);
            }
        }
    }
}

#[test]
fn esc_cancels_in_every_tool_and_is_each_one_s_one_key_hint_never_dropped() {
    for scope in [ToolScope::Both, ToolScope::Snap] {
        let never_dropped: Vec<&ShortcutDef> = TOOL_KEYS
            .iter()
            .filter(|def| def.scope == Scope::Tool(scope) && def.hint.is_some_and(|hint| hint.priority == 0))
            .collect();
        assert_eq!(never_dropped.len(), 1, "{scope:?}");
        assert!(never_dropped[0].keys.iter().any(|combo| combo.key == KeyRef::Escape), "{scope:?}");
    }
    let span_or_pick = |def: &&ShortcutDef| def.scope != Scope::Tool(ToolScope::Snap);
    let none_dropped = TOOL_KEYS.iter().filter(span_or_pick).filter(|def| def.hint.is_some_and(|hint| hint.priority == 0));
    assert_eq!(none_dropped.count(), 1, "Hexspan and Hexpick never drop Esc alone");
    assert_eq!(TOOL_KEYS[0].id, "tool.cancel", "Esc leads Hexspan's and Hexpick's hint lists");
}

/// The gestures one tool in one mode lists, whatever their priority: Hexpick
/// has no mode, so `None` takes every Hexpick gesture whatever modes it names.
fn gestures_of(scope: ToolScope, mode: Option<Mode>) -> Vec<&'static PointerKey> {
    let heard = |key: &&PointerKey| key.scope == scope || key.scope == ToolScope::Both;
    let listed = |key: &&PointerKey| match (mode, key.hint) {
        (Some(mode), Some(hint)) => hint.modes.is_empty() || hint.modes.contains(&mode),
        (None, Some(_)) => true,
        (_, None) => false,
    };
    POINTER_KEYS.iter().filter(heard).filter(listed).collect()
}

#[test]
fn each_tool_and_mode_lists_one_main_gesture_that_is_never_dropped_and_the_rest_can_go() {
    let main = |gestures: Vec<&PointerKey>| {
        gestures.iter().filter(|key| key.hint.is_some_and(|hint| hint.priority == 0)).map(|key| key.id).collect::<Vec<_>>()
    };
    for mode in Mode::ALL {
        let found = main(gestures_of(ToolScope::Span, Some(mode)));
        assert_eq!(found.len(), 1, "{mode:?} has one main gesture, found {found:?}");
    }
    assert_eq!(main(gestures_of(ToolScope::Pick, None)), ["pointer.click_pick"]);
    for key in POINTER_KEYS.iter().filter(|key| key.shift) {
        assert!(key.hint.is_none_or(|hint| hint.priority > 0), "{}: a Shift variant is never the main action", key.id);
    }
}

#[test]
fn hexpicks_gestures_name_no_mode_and_the_wheel_has_no_hint() {
    for key in POINTER_KEYS.iter().filter(|key| key.scope == ToolScope::Pick) {
        assert!(key.hint.is_none_or(|hint| hint.modes.is_empty()), "{}: Hexpick has no modes", key.id);
    }
    let wheel = POINTER_KEYS.iter().find(|key| key.pointer == Pointer::Wheel).expect("the wheel zooms the loupe");
    assert_eq!((wheel.scope, wheel.hint), (ToolScope::Both, None));
}

#[test]
fn hexpicks_own_keys_name_no_mode_and_only_the_digits_go_by_place() {
    for def in &TOOL_KEYS {
        if def.scope == Scope::Tool(ToolScope::Pick) {
            assert!(def.hint.is_none_or(|hint| hint.modes.is_empty()), "{}: Hexpick has no modes", def.id);
        }
        for combo in def.keys {
            assert_eq!(combo.by_place, matches!(combo.key, KeyRef::Digit(_)), "{}", def.id);
        }
    }
}

#[test]
fn every_tool_and_surface_key_is_found_by_its_id() {
    for def in TOOL_KEYS.iter().chain(SURFACE_KEYS.iter()) {
        assert_eq!(key_by_id(def.id), Some(def));
    }
    assert_eq!(key_by_id("no.such.key"), None);
}
