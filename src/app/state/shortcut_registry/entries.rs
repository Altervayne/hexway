//! The registry's entries: every global shortcut as the settings stand now,
//! one per row of the global table and one per hive and per routine, in the
//! table's order. Each carries the chord its setting holds and the chord
//! registration asks for, which differ where a gate holds a bound chord back:
//! the tray's while Hexway does not hold the tray, the dock's step while no
//! screen has a dock, a routine's while it cannot run. A shortcut whose
//! module is not added has no entry: its setting keeps the chord, which is free
//! meanwhile. Print Screen's switch binds no chord and has no entry here
//! (`switch`).

// -- Crate Imports --
use super::status::Inactive;
use crate::app::state::hive_hotkeys::gated_chord;
use crate::app::state::hive_state::HotkeyUse;
use crate::config::{EffectiveSettings, HexpickSettings, HotkeyChord, HotkeySetting, Module, ModuleSet, SettingsStore};
use crate::platform::PrintScreenOwner;
use crate::shortcuts::{GLOBALS, GlobalShortcut};
use crate::ui::HotkeyTarget;

/// What the registry reads, gathered from the state in one place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct ShortcutSources<'state> {
    /// The modules added: the others' shortcuts are not there.
    pub(in crate::app::state) modules: ModuleSet,
    pub(in crate::app::state) start: HotkeySetting,
    pub(in crate::app::state) put_back: HotkeySetting,
    pub(in crate::app::state) quiet: HotkeySetting,
    pub(in crate::app::state) tray: HotkeySetting,
    pub(in crate::app::state) tray_held: bool,
    pub(in crate::app::state) history: HotkeySetting,
    pub(in crate::app::state) ring: HotkeySetting,
    pub(in crate::app::state) dock_step: HotkeySetting,
    /// Whether some screen is in dock form.
    pub(in crate::app::state) docked: bool,
    /// Hexspan's and Hexpick's chords as the screen tools last read Hexpick's
    /// file: what registers.
    pub(in crate::app::state) measure_registered: Option<HotkeyChord>,
    pub(in crate::app::state) pick_registered: Option<HotkeyChord>,
    /// The same chords as the open Hexpick settings hold them: what a chord
    /// being recorded is checked against.
    pub(in crate::app::state) measure_stored: HotkeySetting,
    pub(in crate::app::state) pick_stored: HotkeySetting,
    /// Hexsnap's chord as Hexway last read Hexsnap's file: what registers,
    /// and what a chord being recorded is checked against.
    pub(in crate::app::state) snap: Option<HotkeyChord>,
    /// Hexsnap's Print Screen switch, and who Windows' option gives the key.
    pub(in crate::app::state) print_screen: bool,
    pub(in crate::app::state) print_screen_owner: PrintScreenOwner,
    /// Hexboard's chord as its open settings hold it.
    pub(in crate::app::state) clipboard: HotkeySetting,
    /// Each hive's id and chord, in store order.
    pub(in crate::app::state) hives: Vec<(&'state str, HotkeySetting)>,
    pub(in crate::app::state) routines: Vec<RoutineSource<'state>>,
}

/// What registration reads beyond the settings files: the modules added,
/// whether Hexway holds
/// the tray, whether some screen has a dock, Hexspan's and Hexpick's chords as
/// the screen tools last read them, Print Screen's switch and Windows'
/// option as last read, and Hexboard's chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct LiveFacts {
    pub(in crate::app::state) modules: ModuleSet,
    pub(in crate::app::state) tray_held: bool,
    pub(in crate::app::state) docked: bool,
    pub(in crate::app::state) measure: Option<HotkeyChord>,
    pub(in crate::app::state) pick: Option<HotkeyChord>,
    pub(in crate::app::state) snap: Option<HotkeyChord>,
    pub(in crate::app::state) print_screen: bool,
    pub(in crate::app::state) print_screen_owner: PrintScreenOwner,
    pub(in crate::app::state) clipboard: HotkeySetting,
}

impl<'state> ShortcutSources<'state> {
    /// The sources as `effective`, `store` and Hexpick's open settings hold
    /// them, with what `live` says.
    pub(in crate::app::state) fn gather(
        effective: &EffectiveSettings,
        store: &'state SettingsStore,
        live: LiveFacts,
        hexpick: &HexpickSettings,
    ) -> ShortcutSources<'state> {
        ShortcutSources {
            modules: live.modules,
            start: effective.start_hotkey,
            put_back: effective.hives.put_back_hotkey,
            quiet: effective.quiet.hotkey,
            tray: effective.tray.hotkey,
            tray_held: live.tray_held,
            history: effective.history.hotkey,
            ring: effective.ring.hotkey,
            dock_step: effective.dock.step_hotkey,
            docked: live.docked,
            measure_registered: live.measure,
            pick_registered: live.pick,
            measure_stored: hexpick.ruler.hotkey,
            pick_stored: hexpick.picker.hotkey,
            snap: live.snap,
            print_screen: live.print_screen,
            print_screen_owner: live.print_screen_owner,
            clipboard: live.clipboard,
            hives: store.hives().iter().map(|hive| (hive.id.as_str(), hive.hotkey)).collect(),
            routines: store
                .start()
                .routines()
                .iter()
                .map(|routine| RoutineSource { id: &routine.id, hotkey: routine.hotkey, usable: routine.usable })
                .collect(),
        }
    }
}

/// A routine's id and chord, and whether it can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct RoutineSource<'state> {
    pub(in crate::app::state) id: &'state str,
    pub(in crate::app::state) hotkey: HotkeySetting,
    pub(in crate::app::state) usable: bool,
}

/// One global shortcut as the settings stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct ShortcutEntry {
    pub(in crate::app::state) target: HotkeyTarget,
    /// The chord its setting holds, registered or not.
    pub(in crate::app::state) bound: Option<HotkeyChord>,
    /// The chord registration asks for: none while unbound or held back.
    pub(in crate::app::state) live: Option<HotkeyChord>,
    /// The gate holding a bound chord back, when one does.
    pub(in crate::app::state) inactive: Option<Inactive>,
}

/// Whether what `shortcut` opens is there with `modules` added. Every row is
/// named, so a new one does not build without its answer.
pub(super) fn is_added(shortcut: GlobalShortcut, modules: ModuleSet) -> bool {
    match shortcut {
        GlobalShortcut::Measure => modules.has(Module::Hexspan),
        GlobalShortcut::Pick => modules.has(Module::Hexpick),
        GlobalShortcut::Capture | GlobalShortcut::Snap => modules.has(Module::Hexsnap),
        GlobalShortcut::Clipboard => modules.has(Module::Hexboard),
        GlobalShortcut::History => modules.shares(ModuleSet::WITH_HISTORY),
        GlobalShortcut::Start
        | GlobalShortcut::PutBack
        | GlobalShortcut::Quiet
        | GlobalShortcut::Tray
        | GlobalShortcut::QuickRing
        | GlobalShortcut::Hive
        | GlobalShortcut::Routine
        | GlobalShortcut::DockStep => true,
    }
}

/// Every global shortcut whose module is added, in the global table's order.
pub(in crate::app::state) fn entries(sources: &ShortcutSources) -> Vec<ShortcutEntry> {
    let mut entries = Vec::new();
    for row in GLOBALS.iter().filter(|row| is_added(row.shortcut, sources.modules)) {
        match row.shortcut {
            GlobalShortcut::Start => entries.push(plain(HotkeyTarget::Start, sources.start)),
            GlobalShortcut::PutBack => entries.push(plain(HotkeyTarget::PutBack, sources.put_back)),
            GlobalShortcut::Quiet => entries.push(plain(HotkeyTarget::Quiet, sources.quiet)),
            GlobalShortcut::Tray => entries.push(ShortcutEntry {
                target: HotkeyTarget::Tray,
                bound: chord_of(sources.tray),
                live: gated_chord(sources.tray, sources.tray_held),
                inactive: (!sources.tray_held).then_some(Inactive::TrayNotHeld),
            }),
            GlobalShortcut::DockStep => entries.push(ShortcutEntry {
                target: HotkeyTarget::DockStep,
                bound: chord_of(sources.dock_step),
                live: gated_chord(sources.dock_step, sources.docked),
                inactive: (!sources.docked).then_some(Inactive::NoDock),
            }),
            GlobalShortcut::History => entries.push(plain(HotkeyTarget::History, sources.history)),
            GlobalShortcut::QuickRing => entries.push(plain(HotkeyTarget::QuickRing, sources.ring)),
            GlobalShortcut::Measure => {
                entries.push(tool(HotkeyTarget::Measure, sources.measure_stored, sources.measure_registered));
            }
            GlobalShortcut::Pick => entries.push(tool(HotkeyTarget::Pick, sources.pick_stored, sources.pick_registered)),
            GlobalShortcut::Capture => {
                let stored = sources.snap.map_or(HotkeySetting::Off, HotkeySetting::Chord);
                entries.push(tool(HotkeyTarget::Snap, stored, sources.snap));
            }
            // Print Screen alone is no chord: it neither holds nor takes one.
            GlobalShortcut::Snap => {}
            GlobalShortcut::Clipboard => entries.push(plain(HotkeyTarget::Clipboard, sources.clipboard)),
            GlobalShortcut::Hive => entries.extend(
                sources.hives.iter().map(|(id, hotkey)| plain(HotkeyTarget::Hive((*id).to_owned()), *hotkey)),
            ),
            GlobalShortcut::Routine => entries.extend(sources.routines.iter().map(|routine| ShortcutEntry {
                target: HotkeyTarget::Routine(routine.id.to_owned()),
                bound: chord_of(routine.hotkey),
                live: chord_of(routine.hotkey).filter(|_| routine.usable),
                inactive: (!routine.usable).then_some(Inactive::NotUsable),
            })),
        }
    }
    entries
}

/// The numbered hotkey `target` registers as; `None` for Start, which keeps
/// its own registration.
pub(in crate::app::state) fn usage_of(target: HotkeyTarget) -> Option<HotkeyUse> {
    match target {
        HotkeyTarget::Start => None,
        HotkeyTarget::PutBack => Some(HotkeyUse::PutBack),
        HotkeyTarget::Quiet => Some(HotkeyUse::Quiet),
        HotkeyTarget::Tray => Some(HotkeyUse::Tray),
        HotkeyTarget::DockStep => Some(HotkeyUse::DockStep),
        HotkeyTarget::History => Some(HotkeyUse::History),
        HotkeyTarget::QuickRing => Some(HotkeyUse::QuickRing),
        HotkeyTarget::Measure => Some(HotkeyUse::Measure),
        HotkeyTarget::Pick => Some(HotkeyUse::Pick),
        HotkeyTarget::Snap => Some(HotkeyUse::Snap),
        HotkeyTarget::Clipboard => Some(HotkeyUse::Clipboard),
        HotkeyTarget::Hive(id) => Some(HotkeyUse::Hive(id)),
        HotkeyTarget::Routine(id) => Some(HotkeyUse::Routine(id)),
    }
}

/// The row a numbered hotkey's chord is recorded for.
pub(in crate::app::state) fn target_of(usage: &HotkeyUse) -> HotkeyTarget {
    match usage {
        HotkeyUse::PutBack => HotkeyTarget::PutBack,
        HotkeyUse::Quiet => HotkeyTarget::Quiet,
        HotkeyUse::Tray => HotkeyTarget::Tray,
        HotkeyUse::DockStep => HotkeyTarget::DockStep,
        HotkeyUse::History => HotkeyTarget::History,
        HotkeyUse::QuickRing => HotkeyTarget::QuickRing,
        HotkeyUse::Measure => HotkeyTarget::Measure,
        HotkeyUse::Pick => HotkeyTarget::Pick,
        HotkeyUse::Snap => HotkeyTarget::Snap,
        HotkeyUse::Clipboard => HotkeyTarget::Clipboard,
        HotkeyUse::Hive(id) => HotkeyTarget::Hive(id.clone()),
        HotkeyUse::Routine(id) => HotkeyTarget::Routine(id.clone()),
    }
}

/// An entry no gate holds back.
fn plain(target: HotkeyTarget, setting: HotkeySetting) -> ShortcutEntry {
    ShortcutEntry { target, bound: chord_of(setting), live: chord_of(setting), inactive: None }
}

/// A screen tool's entry: bound by the file as it is open, registered as the
/// tool last read it.
fn tool(target: HotkeyTarget, stored: HotkeySetting, registered: Option<HotkeyChord>) -> ShortcutEntry {
    ShortcutEntry { target, bound: chord_of(stored), live: registered, inactive: None }
}

fn chord_of(setting: HotkeySetting) -> Option<HotkeyChord> {
    match setting {
        HotkeySetting::Chord(chord) => Some(chord),
        HotkeySetting::Off => None,
    }
}
