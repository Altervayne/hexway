//! The global table's rows against the hotkeys' targets: each target has one
//! row, each row but Print Screen's switch has a target, the entries come
//! out in the table's order with the switch after Hexsnap's chord and before
//! the hives, and each row names the file its chord or its switch is
//! committed to; Hexsnap's file is committed to by no row here. A hotkey
//! heard while recording is for the row its number registered.

// -- Crate Imports --
use super::entries::target_of;
use super::oracle;
use crate::app::state::hive_state::HotkeyUse;
use crate::app::state::hexpick_files::{SettingsFile, file_of};
use crate::shortcuts::{Binding, GLOBALS, GlobalShortcut, KeyFile};
use crate::ui::HotkeyTarget;

/// The global table's row for `target`. No arm is a wildcard, so a new
/// target does not compile until it is given a row.
fn row_of(target: &HotkeyTarget) -> GlobalShortcut {
    match target {
        HotkeyTarget::Start => GlobalShortcut::Start,
        HotkeyTarget::PutBack => GlobalShortcut::PutBack,
        HotkeyTarget::Quiet => GlobalShortcut::Quiet,
        HotkeyTarget::Tray => GlobalShortcut::Tray,
        HotkeyTarget::History => GlobalShortcut::History,
        HotkeyTarget::QuickRing => GlobalShortcut::QuickRing,
        HotkeyTarget::Measure => GlobalShortcut::Measure,
        HotkeyTarget::Pick => GlobalShortcut::Pick,
        HotkeyTarget::Snap => GlobalShortcut::Capture,
        HotkeyTarget::Clipboard => GlobalShortcut::Clipboard,
        HotkeyTarget::Hive(_) => GlobalShortcut::Hive,
        HotkeyTarget::Routine(_) => GlobalShortcut::Routine,
        HotkeyTarget::DockStep => GlobalShortcut::DockStep,
    }
}

fn every_target() -> [HotkeyTarget; 13] {
    [
        HotkeyTarget::Start,
        HotkeyTarget::PutBack,
        HotkeyTarget::Quiet,
        HotkeyTarget::Tray,
        HotkeyTarget::History,
        HotkeyTarget::QuickRing,
        HotkeyTarget::Measure,
        HotkeyTarget::Pick,
        HotkeyTarget::Snap,
        HotkeyTarget::Clipboard,
        HotkeyTarget::Hive("work".to_owned()),
        HotkeyTarget::Routine("morning".to_owned()),
        HotkeyTarget::DockStep,
    ]
}

/// The table's rows: the targets' in their order, and Print Screen's switch
/// right after Hexsnap's chord.
fn every_row() -> Vec<GlobalShortcut> {
    let mut rows: Vec<GlobalShortcut> = every_target().iter().map(row_of).collect();
    let capture = rows.iter().position(|row| *row == GlobalShortcut::Capture).expect("Hexsnap has a row");
    rows.insert(capture + 1, GlobalShortcut::Snap);
    rows
}

#[test]
fn every_hotkey_target_has_one_global_row_and_every_row_but_the_switch_a_target() {
    for target in every_target() {
        let rows = GLOBALS.iter().filter(|row| row.shortcut == row_of(&target)).count();
        assert_eq!(rows, 1, "{target:?}");
    }
    for row in &GLOBALS {
        let targeted = every_target().iter().any(|target| row_of(target) == row.shortcut);
        if row.shortcut == GlobalShortcut::Snap {
            assert!(!targeted, "the switch is no chord's row");
            assert!(matches!(row.def.binding, Binding::Switch(_)), "{} is a switch", row.def.id);
        } else {
            assert!(targeted, "{} has no target", row.def.id);
        }
    }
    let rows: Vec<GlobalShortcut> = GLOBALS.iter().map(|row| row.shortcut).collect();
    assert_eq!(every_row(), rows, "the entries come out in the table's order, the switch after Hexsnap's chord");
}

#[test]
fn each_global_rows_file_is_the_one_its_chord_is_committed_to() {
    for target in every_target() {
        let row = GLOBALS.iter().find(|row| row.shortcut == row_of(&target)).expect("every target has a row");
        let Binding::Rebindable(rebindable) = row.def.binding else {
            panic!("{} is rebindable", row.def.id);
        };
        let file = match rebindable.file {
            KeyFile::Hexway => SettingsFile::Hexway,
            KeyFile::Hexpick => SettingsFile::Hexpick,
            KeyFile::Hexspan => SettingsFile::Hexspan,
            KeyFile::Hexsnap => SettingsFile::Hexsnap,
            KeyFile::Hexboard => SettingsFile::Hexboard,
        };
        assert_eq!(file, file_of(&target), "{}", row.def.id);
    }
    let snap = GLOBALS.iter().find(|row| row.shortcut == GlobalShortcut::Snap).expect("the switch has a row");
    let Binding::Switch(switch) = snap.def.binding else {
        panic!("{} is a switch", snap.def.id);
    };
    assert_eq!(switch.file, KeyFile::Hexsnap, "the switch is kept in Hexsnap's file");
}

#[test]
fn a_hotkey_heard_while_recording_is_for_the_row_the_old_dispatch_named() {
    let usages = [
        HotkeyUse::PutBack,
        HotkeyUse::Quiet,
        HotkeyUse::Tray,
        HotkeyUse::DockStep,
        HotkeyUse::History,
        HotkeyUse::QuickRing,
        HotkeyUse::Measure,
        HotkeyUse::Pick,
        HotkeyUse::Snap,
        HotkeyUse::Clipboard,
        HotkeyUse::Hive("work".to_owned()),
        HotkeyUse::Routine("morning".to_owned()),
    ];
    for usage in usages {
        assert_eq!(Some(target_of(&usage)), oracle::recorded_target(Some(usage.clone())), "{usage:?}");
        assert_eq!(super::entries::usage_of(target_of(&usage)), Some(usage));
    }
    assert_eq!(super::entries::usage_of(HotkeyTarget::Start), None, "Start keeps its own registration");
}
