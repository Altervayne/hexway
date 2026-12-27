//! Hexway's global shortcuts, the ones registered with Windows, in the one
//! order that settles a chord two of them name: the earlier keeps it. Start
//! comes first and keeps its own registration; each hive's and each
//! routine's row stands for one shortcut per hive or routine, in the order
//! their store keeps them. The dock's step comes last: it has a chord nobody
//! chose, which takes none a person did. Hexsnap's Print Screen is a switch: no chord names
//! Print Screen alone, so it never settles a clash, and it keeps its own
//! registration.

// -- Crate Imports --
use super::def::{Binding, Combo, KeyFile, KeyRef, Owner, Rebindable, Scope, ShortcutDef, Switch};
use crate::config::{EffectiveDock, HotkeySetting, SettingKey};

/// Which global shortcut a row of `GLOBALS` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GlobalShortcut {
    Start,
    PutBack,
    Quiet,
    /// The tray's keyboard panel's: registered only while Hexway holds the
    /// tray.
    Tray,
    /// The modules' history's: its panel on a bar that shows it, else its
    /// window.
    History,
    /// The quick ring's.
    QuickRing,
    /// Hexspan's.
    Measure,
    /// Hexpick's.
    Pick,
    /// Hexsnap's: opens the capture overlay.
    Capture,
    /// Hexsnap's Print Screen: taken while its switch is on and Windows'
    /// own screen capture does not hold the key.
    Snap,
    /// Hexboard's: opens the clipboard history's panel.
    Clipboard,
    /// Each hive's.
    Hive,
    /// Each routine's: registered only while the routine can run.
    Routine,
    /// The step through the top bar, the shelf and the dock: registered only
    /// while a screen is in dock form.
    DockStep,
}

/// A global shortcut and what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GlobalDef {
    pub(crate) shortcut: GlobalShortcut,
    pub(crate) def: ShortcutDef,
}

/// Every global shortcut: the chords in the order that settles a clash, and
/// Print Screen's switch after Hexsnap's chord, which registers on its own
/// after the chords and settles nothing.
pub(crate) const GLOBALS: [GlobalDef; 14] = [
    global(GlobalShortcut::Start, "hexway.start", Owner::Hexway, KeyFile::Hexway, HotkeySetting::DEFAULT, Some(SettingKey::StartHotkey)),
    global(GlobalShortcut::PutBack, "hexway.put_back", Owner::Hexway, KeyFile::Hexway, HotkeySetting::Off, Some(SettingKey::HivePutBackHotkey)),
    global(GlobalShortcut::Quiet, "hexway.quiet", Owner::Hexway, KeyFile::Hexway, HotkeySetting::Off, Some(SettingKey::QuietHotkey)),
    global(GlobalShortcut::Tray, "hexway.tray", Owner::Hexway, KeyFile::Hexway, HotkeySetting::Off, Some(SettingKey::TrayHotkey)),
    global(GlobalShortcut::History, "history.open", Owner::Hexway, KeyFile::Hexway, HotkeySetting::Off, Some(SettingKey::HistoryHotkey)),
    global(GlobalShortcut::QuickRing, "ring.open", Owner::Hexway, KeyFile::Hexway, HotkeySetting::Off, Some(SettingKey::RingHotkey)),
    global(GlobalShortcut::Measure, "hexspan.measure", Owner::Hexspan, KeyFile::Hexspan, HotkeySetting::Off, None),
    global(GlobalShortcut::Pick, "hexpick.pick", Owner::Hexpick, KeyFile::Hexpick, HotkeySetting::Off, None),
    global(GlobalShortcut::Capture, "hexsnap.capture", Owner::Hexsnap, KeyFile::Hexsnap, HotkeySetting::Off, None),
    switch(GlobalShortcut::Snap, "hexsnap.print_screen", Owner::Hexsnap, KeyFile::Hexsnap, false, &PRINT_SCREEN),
    global(GlobalShortcut::Clipboard, "hexboard.open", Owner::Hexboard, KeyFile::Hexboard, HotkeySetting::Off, None),
    global(GlobalShortcut::Hive, "hive", Owner::Hives, KeyFile::Hexway, HotkeySetting::Off, None),
    global(GlobalShortcut::Routine, "routine", Owner::Routines, KeyFile::Hexway, HotkeySetting::Off, None),
    global(GlobalShortcut::DockStep, "dock.step", Owner::Hexway, KeyFile::Hexway, EffectiveDock::DEFAULT.step_hotkey, Some(SettingKey::StepHotkey)),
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

/// Print Screen alone.
const PRINT_SCREEN: [Combo; 1] = [Combo::bare(KeyRef::PrintScreen)];

const fn switch(
    shortcut: GlobalShortcut,
    id: &'static str,
    owner: Owner,
    file: KeyFile,
    default: bool,
    keys: &'static [Combo],
) -> GlobalDef {
    let binding = Binding::Switch(Switch { file, default });
    GlobalDef { shortcut, def: ShortcutDef { id, owner, scope: Scope::Global, keys, binding, hint: None } }
}
