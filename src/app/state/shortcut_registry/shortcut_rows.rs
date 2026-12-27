//! The registry as the Keyboard page reads it: one line for each global
//! shortcut as the settings stand and for each fixed key of the tool and
//! surface tables, each in the group of who owns it and in the state the
//! registry found it in; of a module not added, only the shortcut that opens
//! it, which says so. Of two shortcuts asking for one chord, the earlier in the
//! registration order keeps it and the later does not work; a fixed key behind
//! a chord some shortcut holds never arrives. A pure read of the sources and
//! the refusals; nothing is registered.

// -- Crate Imports --
use super::AppState;
use super::entries::{ShortcutEntry, ShortcutSources, entries, target_of};
use super::status::{Inactive, Refusal, RefusalBook, ShortcutStatus, status_of};
use crate::app::state::hotkey_sync::HotkeyHolder;
use crate::config::{HotkeyChord, HotkeyKey, HotkeySetting, Module, ModuleSet, WinKeyOwner};
use crate::platform::{WinChord, WinChordMods};
use crate::shortcuts::{Combo, KeyRef, POINTER_KEYS, SURFACE_KEYS, Scope, ShortcutDef, Surface, TOOL_KEYS, ToolScope};
use crate::ui::{Holder, HotkeyTarget, LineSource, LineState, ListGroup, ShortcutLine, WinKey};

/// Whether the Windows key hook takes the key alone, the chords with it, and
/// Win+V, which has a switch of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct WinTaken {
    pub(in crate::app::state) tap: bool,
    pub(in crate::app::state) chords: bool,
    pub(in crate::app::state) clipboard: bool,
}

impl AppState {
    /// The Keyboard page's lines now.
    pub(in crate::app::state) fn shortcut_lines(&self) -> Vec<ShortcutLine> {
        let name_of = |target: &HotkeyTarget| self.hive_name(target);
        let keys = self.effective_win_keys();
        let holds = self.takeover.phase.holds();
        let chords = holds && keys.shortcuts == WinKeyOwner::Hexway;
        let clipboard = chords && self.board_wants_win_v();
        let taken = WinTaken { tap: holds && keys.win_key == WinKeyOwner::Hexway, chords, clipboard };
        shortcut_lines(&self.shortcut_sources(), &self.hives.refusals, (self.hotkey_failures_quiet(), taken), &name_of)
    }
}

/// The Windows key chords the hook takes, as the hook names them. The match
/// below has no wildcard: a chord the hook learns must be given a line here.
const WIN_CHORDS: [WinChord; 6] = [
    WinChord::Start,
    WinChord::Number(1, WinChordMods { shift: false, control: false, alt: false }),
    WinChord::Tray,
    WinChord::Taskbar,
    WinChord::QuickLink,
    WinChord::ClipboardHistory,
];

fn win_key_of(chord: WinChord) -> WinKey {
    match chord {
        WinChord::Start => WinKey::Tap,
        WinChord::Number(..) => WinKey::Number,
        WinChord::Tray => WinKey::Tray,
        WinChord::Taskbar => WinKey::Taskbar,
        WinChord::QuickLink => WinKey::QuickLink,
        WinChord::ClipboardHistory => WinKey::ClipboardHistory,
    }
}

/// Every line, the global shortcuts first in the registry's order, then the
/// Windows key chords, then the tool keys and the surface keys in their
/// tables' order. `quiet` is whether the startup tries still run.
pub(in crate::app::state) fn shortcut_lines(
    sources: &ShortcutSources,
    refusals: &RefusalBook,
    (quiet, taken): (bool, WinTaken),
    name_of: &dyn Fn(&HotkeyTarget) -> String,
) -> Vec<ShortcutLine> {
    let all = entries(sources);
    let holder = |target: &HotkeyTarget| Holder { target: target.clone(), name: named(target, name_of) };
    let mut lines: Vec<ShortcutLine> = all
        .iter()
        .enumerate()
        .map(|(index, entry)| ShortcutLine {
            group: group_of(&entry.target),
            source: LineSource::Hotkey {
                target: entry.target.clone(),
                name: named(&entry.target, name_of),
                hotkey: entry.bound.map_or(HotkeySetting::Off, HotkeySetting::Chord),
            },
            state: state_of(&all, index, status_of(entry, refusals, quiet), &holder),
        })
        .collect();
    lines.extend(missing_lines(sources));
    for win in WIN_CHORDS.map(win_key_of) {
        let (group, held) = match win {
            WinKey::ClipboardHistory if !sources.modules.has(Module::Hexboard) => continue,
            WinKey::ClipboardHistory => (ListGroup::Hexboard, taken.clipboard),
            WinKey::Tap => (ListGroup::Hexway, taken.tap),
            _ => (ListGroup::Hexway, taken.chords),
        };
        let state = if held { LineState::Working } else { LineState::WaitsForWindows };
        lines.push(ShortcutLine { group, source: LineSource::Win(win), state });
    }
    let taken: Vec<(HotkeyChord, &ShortcutEntry)> =
        all.iter().filter_map(|entry| entry.live.map(|chord| (chord, entry))).collect();
    for def in TOOL_KEYS.iter().chain(SURFACE_KEYS.iter()) {
        let state = shadow_of(def, &taken, &holder);
        for group in groups_of(def, sources.modules) {
            lines.push(ShortcutLine { group, source: LineSource::Table(def.id), state: state.clone() });
        }
    }
    // The mouse gestures follow their tools' keys; no global chord shadows one.
    for key in &POINTER_KEYS {
        for group in tool_groups(key.scope, sources.modules) {
            lines.push(ShortcutLine { group, source: LineSource::Table(key.id), state: LineState::Working });
        }
    }
    lines
}

/// The shortcut that opens each module that is not added: it keeps its keys
/// and registers nothing.
fn missing_lines(sources: &ShortcutSources) -> impl Iterator<Item = ShortcutLine> {
    let tools = [
        (Module::Hexspan, HotkeyTarget::Measure, sources.measure_stored),
        (Module::Hexpick, HotkeyTarget::Pick, sources.pick_stored),
        (Module::Hexsnap, HotkeyTarget::Snap, sources.snap.map_or(HotkeySetting::Off, HotkeySetting::Chord)),
        (Module::Hexboard, HotkeyTarget::Clipboard, sources.clipboard),
    ];
    let added = sources.modules;
    tools.into_iter().filter(move |(module, ..)| !added.has(*module)).map(|(module, target, hotkey)| ShortcutLine {
        group: group_of(&target),
        source: LineSource::Hotkey { target, name: None, hotkey },
        state: LineState::NotAdded(module),
    })
}

/// A hive's or a routine's name; other shortcuts have none.
fn named(target: &HotkeyTarget, name_of: &dyn Fn(&HotkeyTarget) -> String) -> Option<String> {
    matches!(target, HotkeyTarget::Hive(_) | HotkeyTarget::Routine(_)).then(|| name_of(target))
}

/// The group a global shortcut is listed in.
fn group_of(target: &HotkeyTarget) -> ListGroup {
    match target {
        HotkeyTarget::Start => ListGroup::Start,
        HotkeyTarget::Quiet | HotkeyTarget::Tray | HotkeyTarget::DockStep | HotkeyTarget::History | HotkeyTarget::QuickRing => ListGroup::Hexway,
        HotkeyTarget::PutBack | HotkeyTarget::Hive(_) => ListGroup::Hives,
        HotkeyTarget::Routine(_) => ListGroup::Routines,
        HotkeyTarget::Measure => ListGroup::Hexspan,
        HotkeyTarget::Pick => ListGroup::Hexpick,
        HotkeyTarget::Snap => ListGroup::Hexsnap,
        HotkeyTarget::Clipboard => ListGroup::Hexboard,
    }
}

/// The groups a screen tool's key or gesture is listed in, of the `modules`
/// added: one both tools hear is listed in each.
fn tool_groups(scope: ToolScope, modules: ModuleSet) -> Vec<ListGroup> {
    const SPAN: (Module, ListGroup) = (Module::Hexspan, ListGroup::Hexspan);
    const PICK: (Module, ListGroup) = (Module::Hexpick, ListGroup::Hexpick);
    const SNAP: (Module, ListGroup) = (Module::Hexsnap, ListGroup::Hexsnap);
    let tools: &[(Module, ListGroup)] = match scope {
        ToolScope::Span => &[SPAN],
        ToolScope::Pick => &[PICK],
        ToolScope::Both => &[SPAN, PICK],
        ToolScope::Snap => &[SNAP],
    };
    tools.iter().filter(|(module, _)| modules.has(*module)).map(|(_, group)| *group).collect()
}

/// The groups a fixed key is listed in, of the `modules` added.
fn groups_of(def: &ShortcutDef, modules: ModuleSet) -> Vec<ListGroup> {
    match def.scope {
        Scope::Tool(scope) => tool_groups(scope, modules),
        Scope::Surface(Surface::Video) if !modules.has(Module::Hexsnap) => Vec::new(),
        Scope::Surface(Surface::Start) => vec![ListGroup::Start],
        Scope::Surface(Surface::Settings | Surface::Editor | Surface::Video) => vec![ListGroup::Windows],
        Scope::Surface(Surface::Converter) => vec![ListGroup::Converter],
        Scope::Global => Vec::new(),
    }
}

/// Where global entry `index` stands. A chord asked for twice goes to the
/// earlier entry; the later one does not work, whether or not the refusal
/// has been recorded yet.
fn state_of(
    all: &[ShortcutEntry],
    index: usize,
    status: ShortcutStatus,
    holder: &dyn Fn(&HotkeyTarget) -> Holder,
) -> LineState {
    let entry = &all[index];
    let Some(chord) = entry.live else {
        return match (status, entry.bound) {
            (ShortcutStatus::Inactive(Inactive::TrayNotHeld), Some(bound)) => LineState::WaitsForTray(bound),
            (ShortcutStatus::Inactive(Inactive::NoDock), Some(bound)) => LineState::WaitsForDock(bound),
            (ShortcutStatus::Inactive(Inactive::NotUsable), Some(bound)) => LineState::WaitsToRun(bound),
            _ => LineState::Working,
        };
    };
    let same = |other: &&ShortcutEntry| other.live == Some(chord);
    if let Some(first) = all[..index].iter().find(same) {
        return LineState::ClashLost { other: holder(&first.target), chord };
    }
    match status {
        ShortcutStatus::Refused(Refusal::HeldBy(by)) => {
            let target = match by {
                HotkeyHolder::Start => HotkeyTarget::Start,
                HotkeyHolder::Numbered(usage) => target_of(&usage),
            };
            LineState::ClashLost { other: holder(&target), chord }
        }
        ShortcutStatus::Refused(Refusal::TakenByAnotherApp) => LineState::TakenByApp(chord),
        ShortcutStatus::Refused(Refusal::Os(reason)) => LineState::Refused { chord, reason },
        ShortcutStatus::Pending => LineState::Pending(chord),
        _ => match all[index + 1..].iter().find(same) {
            Some(later) => LineState::ClashKept(holder(&later.target)),
            None => LineState::Working,
        },
    }
}

/// A fixed key that a chord some shortcut holds takes before it arrives.
fn shadow_of(
    def: &ShortcutDef,
    taken: &[(HotkeyChord, &ShortcutEntry)],
    holder: &dyn Fn(&HotkeyTarget) -> Holder,
) -> LineState {
    def.keys
        .iter()
        .filter_map(chord_of)
        .find_map(|chord| taken.iter().find(|(held, _)| *held == chord))
        .map_or(LineState::Working, |(chord, entry)| LineState::Shadowed { by: holder(&entry.target), chord: *chord })
}

/// The global chord a fixed key's keys would be, when they could be one.
fn chord_of(combo: &Combo) -> Option<HotkeyChord> {
    let key = match combo.key {
        KeyRef::Letter(code) => HotkeyKey::Letter(code),
        KeyRef::Digit(code) => HotkeyKey::Digit(code),
        KeyRef::Function(number) => HotkeyKey::Function(number),
        KeyRef::Space => HotkeyKey::Space,
        _ => return None,
    };
    Some(HotkeyChord { control: combo.mods.control, alt: combo.mods.alt, shift: combo.mods.shift, key })
}
