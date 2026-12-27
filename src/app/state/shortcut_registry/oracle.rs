//! The registry's reference, spelled out by hand over the same sources: the
//! hotkeys registration asks for, in order and behind the two gates, and
//! whether it asks for Print Screen, which follows Hexsnap's chord, a
//! module's only while it is added; the hotkey a chord
//! being recorded clashes with, gates ignored; and the row a hotkey heard
//! while recording is for. The tests hold the table-driven lookups to these,
//! case by case.

// -- Crate Imports --
use super::entries::ShortcutSources;
use crate::app::state::hive_hotkeys::gated_chord;
use crate::app::state::hive_state::HotkeyUse;
use crate::config::{HotkeyChord, HotkeySetting, Module};
use crate::platform::PrintScreenOwner;
use crate::ui::HotkeyTarget;

/// Whether a module that keeps a history is added.
fn has_history(sources: &ShortcutSources) -> bool {
    [Module::Hexpick, Module::Hexsnap, Module::Hexspan].into_iter().any(|module| sources.modules.has(module))
}

/// The put-back and hive hotkeys the settings ask for.
pub(super) fn wanted_hive_hotkeys(sources: &ShortcutSources) -> Vec<(HotkeyUse, HotkeyChord)> {
    let mut wanted: Vec<(HotkeyUse, HotkeyChord)> = Vec::new();
    if let HotkeySetting::Chord(chord) = sources.put_back {
        wanted.push((HotkeyUse::PutBack, chord));
    }
    if let HotkeySetting::Chord(chord) = sources.quiet {
        wanted.push((HotkeyUse::Quiet, chord));
    }
    if let Some(chord) = gated_chord(sources.tray, sources.tray_held) {
        wanted.push((HotkeyUse::Tray, chord));
    }
    if let (HotkeySetting::Chord(chord), true) = (sources.history, has_history(sources)) {
        wanted.push((HotkeyUse::History, chord));
    }
    if let HotkeySetting::Chord(chord) = sources.ring {
        wanted.push((HotkeyUse::QuickRing, chord));
    }
    if let (Some(chord), true) = (sources.measure_registered, sources.modules.has(Module::Hexspan)) {
        wanted.push((HotkeyUse::Measure, chord));
    }
    if let (Some(chord), true) = (sources.pick_registered, sources.modules.has(Module::Hexpick)) {
        wanted.push((HotkeyUse::Pick, chord));
    }
    if let (Some(chord), true) = (sources.snap, sources.modules.has(Module::Hexsnap)) {
        wanted.push((HotkeyUse::Snap, chord));
    }
    // Print Screen comes here, as `wants_print_screen` says: no chord.
    if let (HotkeySetting::Chord(chord), true) = (sources.clipboard, sources.modules.has(Module::Hexboard)) {
        wanted.push((HotkeyUse::Clipboard, chord));
    }
    for (id, hotkey) in &sources.hives {
        if let HotkeySetting::Chord(chord) = *hotkey {
            wanted.push((HotkeyUse::Hive((*id).to_owned()), chord));
        }
    }
    for routine in &sources.routines {
        if let (HotkeySetting::Chord(chord), true) = (routine.hotkey, routine.usable) {
            wanted.push((HotkeyUse::Routine(routine.id.to_owned()), chord));
        }
    }
    if let Some(chord) = gated_chord(sources.dock_step, sources.docked) {
        wanted.push((HotkeyUse::DockStep, chord));
    }
    wanted
}

/// Whether registration asks for Print Screen: Hexsnap is added, its switch is on and
/// Windows' option does not give the key to its screen capture.
pub(super) fn wants_print_screen(sources: &ShortcutSources) -> bool {
    sources.modules.has(Module::Hexsnap) && sources.print_screen && sources.print_screen_owner == PrintScreenOwner::Free
}

/// The chord one of Hexway's own hotkeys holds now: none for a module not
/// added.
fn hotkey_of(sources: &ShortcutSources, target: &HotkeyTarget) -> HotkeySetting {
    match target {
        HotkeyTarget::Start => sources.start,
        HotkeyTarget::PutBack => sources.put_back,
        HotkeyTarget::Quiet => sources.quiet,
        HotkeyTarget::Tray => sources.tray,
        HotkeyTarget::DockStep => sources.dock_step,
        HotkeyTarget::History if !has_history(sources) => HotkeySetting::Off,
        HotkeyTarget::Measure if !sources.modules.has(Module::Hexspan) => HotkeySetting::Off,
        HotkeyTarget::Pick if !sources.modules.has(Module::Hexpick) => HotkeySetting::Off,
        HotkeyTarget::Snap if !sources.modules.has(Module::Hexsnap) => HotkeySetting::Off,
        HotkeyTarget::Clipboard if !sources.modules.has(Module::Hexboard) => HotkeySetting::Off,
        HotkeyTarget::Clipboard => sources.clipboard,
        HotkeyTarget::History => sources.history,
        HotkeyTarget::QuickRing => sources.ring,
        HotkeyTarget::Measure => sources.measure_stored,
        HotkeyTarget::Pick => sources.pick_stored,
        HotkeyTarget::Snap => sources.snap.map_or(HotkeySetting::Off, HotkeySetting::Chord),
        HotkeyTarget::Hive(_) | HotkeyTarget::Routine(_) => unreachable!("owner_of scans hives and routines itself"),
    }
}

/// Which of Hexway's hotkeys holds `chord`, if one does.
pub(super) fn owner_of(sources: &ShortcutSources, chord: HotkeyChord) -> Option<HotkeyTarget> {
    let held = HotkeySetting::Chord(chord);
    let fixed = [HotkeyTarget::Start, HotkeyTarget::PutBack, HotkeyTarget::Quiet, HotkeyTarget::Tray, HotkeyTarget::History, HotkeyTarget::QuickRing];
    let tools = [HotkeyTarget::Measure, HotkeyTarget::Pick, HotkeyTarget::Snap, HotkeyTarget::Clipboard];
    if let Some(owner) = fixed.into_iter().chain(tools).find(|owner| hotkey_of(sources, owner) == held) {
        return Some(owner);
    }
    let hive = sources
        .hives
        .iter()
        .find(|(_, hotkey)| *hotkey == held)
        .map(|(id, _)| HotkeyTarget::Hive((*id).to_owned()));
    let routine = hive.or_else(|| {
        sources
            .routines
            .iter()
            .find(|routine| routine.hotkey == held)
            .map(|routine| HotkeyTarget::Routine(routine.id.to_owned()))
    });
    routine.or_else(|| (sources.dock_step == held).then_some(HotkeyTarget::DockStep))
}

/// The row a numbered hotkey heard while recording is for, as the recording
/// branch of the dispatch matched it.
pub(super) fn recorded_target(usage: Option<HotkeyUse>) -> Option<HotkeyTarget> {
    match usage {
        Some(HotkeyUse::PutBack) => Some(HotkeyTarget::PutBack),
        Some(HotkeyUse::Quiet) => Some(HotkeyTarget::Quiet),
        Some(HotkeyUse::Tray) => Some(HotkeyTarget::Tray),
        Some(HotkeyUse::DockStep) => Some(HotkeyTarget::DockStep),
        Some(HotkeyUse::History) => Some(HotkeyTarget::History),
        Some(HotkeyUse::QuickRing) => Some(HotkeyTarget::QuickRing),
        Some(HotkeyUse::Hive(id)) => Some(HotkeyTarget::Hive(id)),
        Some(HotkeyUse::Routine(id)) => Some(HotkeyTarget::Routine(id)),
        Some(HotkeyUse::Measure) => Some(HotkeyTarget::Measure),
        Some(HotkeyUse::Pick) => Some(HotkeyTarget::Pick),
        Some(HotkeyUse::Snap) => Some(HotkeyTarget::Snap),
        Some(HotkeyUse::Clipboard) => Some(HotkeyTarget::Clipboard),
        None => None,
    }
}
