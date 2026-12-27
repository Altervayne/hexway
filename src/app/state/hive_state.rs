//! What `AppState` keeps for hives: which windows their members are, the
//! records that put windows back, the hive brought forward last, the switch
//! under way and the number that cancels it, the hotkeys, and what the
//! chip's Undo would undo. All of it is memory only: bindings and records go
//! when Hexway restarts. Hives on the bar ride at the head of every bar's
//! window list, each under a key no window's slot can have.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

// -- Crate Imports --
use super::AppState;
use super::hive_outlines::OutlineInstance;
use super::hive_rebuild::RebuildWaiting;
use super::routines::run_windows::facts_of;
use crate::app::hives::binding::{Candidate, HiveBindings};
use crate::app::hives::put_back::PutBackStack;
use crate::app::windows::click_net::ClickNet;
use crate::app::windows::grouping::{ListSlot, text_key};
use crate::app::windows::model::WindowModel;
use crate::app::windows::switch_rules::DoubleClickGuard;
use crate::config::{HiveRecord, HotkeyChord};
use crate::platform::{ForeignWindow, HotkeyRegistration, SavedPlacement, WindowHandle, expand_environment_variables};
use crate::ui::copy::Phrase;

/// What the chip's Undo undoes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LineUndo {
    /// Put back what the switch of this number changed.
    PutBack(u64),
    /// Undo the step of the bar's history with this serial, while it is
    /// still the newest.
    BarEdit(u64),
    /// Undo the step of the settings history with this serial, while it is
    /// still the newest: a routine or quick command deleted in its editor.
    SettingsEdit(u64),
}

/// What a numbered hotkey does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum HotkeyUse {
    /// Bring the hive with this id forward, as a click does.
    Hive(String),
    PutBack,
    /// Run the routine with this id, as its tile does.
    Routine(String),
    /// Turn Quiet mode on for an hour, or off.
    Quiet,
    /// Open the tray's icons in the panel the keyboard uses.
    Tray,
    /// Step the keyboard through the top bar, the shelf and the dock.
    DockStep,
    /// Open the modules' history in a panel on a bar, or in its window.
    History,
    /// Open the quick ring, or close it while it is open.
    QuickRing,
    /// Open Hexspan, or close it while it is open.
    Measure,
    /// Open Hexpick, or close it while it is open.
    Pick,
    /// Open Hexsnap; close it while it is open, or stop its delay.
    Snap,
    /// Open the clipboard history's panel, or close it while it is open.
    Clipboard,
}

/// A registered hive or put-back hotkey.
pub(super) struct NumberedHotkey {
    pub(super) number: u16,
    pub(super) usage: HotkeyUse,
    pub(super) chord: HotkeyChord,
    /// Held for its drop, which unregisters it.
    pub(super) _registration: HotkeyRegistration,
}

/// A switch or a put back whose steps are still out on the arranger.
#[derive(Clone, Debug, Default)]
pub(super) struct SwitchUnderWay {
    /// The hive by name, or `None` for a put back.
    pub(super) hive: Option<String>,
    pub(super) name: Phrase,
    pub(super) number: u64,
    /// Every window it moves: another window coming forward ends it.
    pub(super) windows: Vec<ForeignWindow>,
    /// Steps sent and not answered.
    pub(super) waiting: usize,
    /// Members that landed, which their segments show.
    pub(super) landed: Vec<ForeignWindow>,
    /// What the end line names: windows skipped, and why.
    pub(super) notes: Vec<Phrase>,
    pub(super) minimized: usize,
    /// A pick placing one member: ending with nothing to say leaves the
    /// line, and the Undo it offers, as they are.
    pub(super) keeps_line: bool,
}

/// Everything hives keep.
#[derive(Default)]
pub(super) struct HiveState {
    pub(super) bindings: HiveBindings,
    pub(super) put_back: PutBackStack,
    /// The hive brought forward last, by id, until a window outside it comes
    /// forward or another hive does.
    pub(super) active: Option<String>,
    pub(super) switch: Option<SwitchUnderWay>,
    /// The number of the live switch, shared with the arranger: a step of
    /// any other is dropped unrun. Moving it on cancels a switch.
    pub(super) live: Arc<AtomicU64>,
    pub(super) guard: DoubleClickGuard,
    pub(super) hotkeys: Vec<NumberedHotkey>,
    /// Hotkey failures already said, so each is said once.
    pub(super) hotkey_failures: Vec<String>,
    /// Why each hotkey refused at its last try could not register, Start's
    /// included.
    pub(super) refusals: super::shortcut_registry::RefusalBook,
    /// Hexsnap's Print Screen key, held beside the numbered hotkeys.
    pub(super) print_screen: super::print_screen_key::PrintScreenKey,
    pub(super) line_undo: Option<LineUndo>,
    /// Windows put back maximized while not in front, with their own
    /// records: each maximizes when it next comes forward.
    pub(super) maximize_later: Vec<(ForeignWindow, SavedPlacement)>,
    /// A rebuild under way, or waiting for its ask.
    pub(super) rebuild: Option<RebuildWaiting>,
    /// Each screen's placement outline window, made when first needed.
    pub(super) outlines: Vec<OutlineInstance>,
    /// Members placed by a switch, waiting for their second look.
    pub(super) settle: super::hive_extras::HiveSettle,
    /// A dragged button resting over another or a hive.
    pub(super) merge: super::hive_extras::DragMerge,
    /// The hives whose member rows a Wide bar shows.
    pub(super) wide: super::hive_extras::WideHives,
    /// Members the last switch of their hive bound by guess, by hive and
    /// member id, until the person picks or the hive switches again.
    pub(super) guessed: Vec<(String, String)>,
    /// The places equal members compete by, kept per window model state.
    pub(super) spots: super::hive_extras::SpotsMemo,
}

/// The key a hive's button has on every bar.
pub(super) fn hive_key(id: &str) -> u64 {
    text_key(&format!("hive:{id}"))
}

impl HiveState {
    /// A fresh switch number, which stops the switch under way.
    pub(super) fn next_switch(&self) -> u64 {
        self.live.fetch_add(1, Ordering::SeqCst) + 1
    }
}

impl AppState {
    /// The hive whose button has `key`.
    pub(super) fn hive_of_key(&self, key: u64) -> Option<HiveRecord> {
        self.settings
            .session
            .store()
            .hives()
            .iter()
            .find(|hive| hive_key(&hive.id) == key)
            .cloned()
    }

    /// The hive with `id`.
    pub(super) fn hive_named(&self, id: &str) -> Option<HiveRecord> {
        self.settings
            .session
            .store()
            .hives()
            .iter()
            .find(|hive| hive.id == id)
            .cloned()
    }

    /// A fresh switch number: whatever switch was under way stops between its
    /// next two steps.
    pub(super) fn next_switch(&mut self) -> u64 {
        self.hives.next_switch()
    }

    /// The window a slot's menu stands for: its window used most lately.
    pub(super) fn slot_window(&self, slot: &ListSlot) -> Option<isize> {
        slot.windows
            .iter()
            .filter_map(|bits| self.windows.model.entry(*bits))
            .max_by_key(|entry| entry.last_active)
            .map(|entry| entry.bits())
    }

    /// How many of the hive's members have a window open now.
    pub(super) fn open_members(&self, hive: &HiveRecord) -> usize {
        let candidates = self.hive_candidates();
        self.hive_bound(hive, &candidates)
            .iter()
            .filter(|(_, at)| at.is_some())
            .count()
    }

    /// Every tracked window as a member may bind to it.
    pub(super) fn hive_candidates(&self) -> Vec<Candidate<'_>> {
        candidates_of(&self.windows.model, &self.windows.net)
    }
}

/// Every window of `model` as a member may bind to it; one the click check
/// gave up on (`net`) counts as not listed, so no switch picks it.
pub(super) fn candidates_of<'model>(model: &'model WindowModel, net: &ClickNet<WindowHandle>) -> Vec<Candidate<'model>> {
    model
        .entries()
        .iter()
        .map(|entry| Candidate {
            window: entry.window(),
            generation: entry.generation,
            facts: facts_of(entry),
            last_active: entry.last_active,
            listed: net.switchable(entry.is_listed(), entry.window()),
        })
        .collect()
}

/// A path with its `%VAR%` expanded, for matching.
pub(super) fn expanded_path(path: &str) -> String {
    expand_environment_variables(path)
}

