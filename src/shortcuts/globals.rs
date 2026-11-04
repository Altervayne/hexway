//! Hexway's global shortcuts, the ones registered with Windows, in the one
//! order that settles a chord two of them name: the earlier keeps it. Start
//! comes first and keeps its own registration; each hive's and each
//! routine's row stands for one shortcut per hive or routine, in the order
//! their store keeps them.

// -- Crate Imports --
use super::def::{Binding, KeyFile, Owner, Rebindable, Scope, ShortcutDef};
use crate::config::{HotkeySetting, SettingKey};

/// Which global shortcut a row of `GLOBALS` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GlobalShortcut {
    Start,
    PutBack,
    Quiet,
    /// The tray's keyboard panel's: registered only while Hexway holds the
    /// tray.
    Tray,
    /// Hexspan's.
    Measure,
    /// Hexpick's.
    Pick,
    /// Each hive's.
    Hive,
    /// Each routine's: registered only while the routine can run.
    Routine,
}

/// A global shortcut and what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GlobalDef {
    pub(crate) shortcut: GlobalShortcut,
    pub(crate) def: ShortcutDef,
}

/// Every global shortcut, in registration order.
pub(crate) const GLOBALS: [GlobalDef; 8] = [
    global(GlobalShortcut::Start, "hexway.start", Owner::Hexway, KeyFile::Hexway, HotkeySetting::DEFAULT, Some(SettingKey::StartHotkey)),
    global(GlobalShortcut::PutBack, "hexway.put_back", Owner::Hexway, KeyFile::Hexway, HotkeySetting::Off, Some(SettingKey::HivePutBackHotkey)),
    global(GlobalShortcut::Quiet, "hexway.quiet", Owner::Hexway, KeyFile::Hexway, HotkeySetting::Off, Some(SettingKey::QuietHotkey)),
    global(GlobalShortcut::Tray, "hexway.tray", Owner::Hexway, KeyFile::Hexway, HotkeySetting::Off, Some(SettingKey::TrayHotkey)),
    global(GlobalShortcut::Measure, "hexpick.measure", Owner::Hexpick, KeyFile::Hexpick, HotkeySetting::Off, None),
    global(GlobalShortcut::Pick, "hexpick.pick", Owner::Hexpick, KeyFile::Hexpick, HotkeySetting::Off, None),
    global(GlobalShortcut::Hive, "hive", Owner::Hives, KeyFile::Hexway, HotkeySetting::Off, None),
    global(GlobalShortcut::Routine, "routine", Owner::Routines, KeyFile::Hexway, HotkeySetting::Off, None),
];

const fn global(
    shortcut: GlobalShortcut,
    id: &'static str,
    owner: Owner,
    file: KeyFile,
    default: HotkeySetting,
    lock: Option<SettingKey>,
) -> GlobalDef {
    let binding = Binding::Rebindable(Rebindable { file, default, lock });
    GlobalDef { shortcut, def: ShortcutDef { id, owner, scope: Scope::Global, keys: &[], binding, hint: None } }
}
