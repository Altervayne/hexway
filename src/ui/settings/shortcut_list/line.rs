//! What the application hands the Keyboard page for each shortcut it lists:
//! the group it sits in, where its words and keys come from, and the state
//! the registry found it in. The window draws and searches from these and
//! decides nothing about registration.

// -- Crate Imports --
use crate::config::{HotkeyChord, HotkeySetting, Module};
use crate::ui::settings::outcome::HotkeyTarget;

/// The groups of the list, in the order the page shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListGroup {
    Hexway,
    Start,
    Hives,
    Routines,
    Hexspan,
    Hexpick,
    Hexsnap,
    Hexboard,
    /// Hexway's own windows other than Start and the converter: Settings and
    /// the editors.
    Windows,
    /// The converter window.
    Converter,
}

impl ListGroup {
    pub(in crate::ui) const ALL: [ListGroup; 10] = [
        ListGroup::Hexway,
        ListGroup::Start,
        ListGroup::Hives,
        ListGroup::Routines,
        ListGroup::Hexspan,
        ListGroup::Hexpick,
        ListGroup::Hexsnap,
        ListGroup::Hexboard,
        ListGroup::Windows,
        ListGroup::Converter,
    ];
}

/// One listed shortcut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutLine {
    pub group: ListGroup,
    pub source: LineSource,
    pub state: LineState,
}

/// Where a line's keys come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineSource {
    /// A chord a setting holds, which the person can change. `name` is a
    /// hive's or a routine's own.
    Hotkey { target: HotkeyTarget, name: Option<String>, hotkey: HotkeySetting },
    /// A fixed key of the shortcut tables, by its id there.
    Table(&'static str),
    /// A Windows key chord Hexway takes.
    Win(WinKey),
}

/// The Windows key chords Hexway takes while it holds the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinKey {
    /// The key alone.
    Tap,
    /// With 1 to 9.
    Number,
    Tray,
    Taskbar,
    QuickLink,
    /// Win+V, Hexboard's by a switch of its own.
    ClipboardHistory,
}

/// A shortcut another line points at, by what the person calls it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    pub target: HotkeyTarget,
    pub name: Option<String>,
}

/// What the registry found a line in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineState {
    /// Nothing to say: it works, or it has no keys to work.
    Working,
    /// Another shortcut asks for the same chord and registers after this one.
    ClashKept(Holder),
    /// Another shortcut registers the same chord first.
    ClashLost { other: Holder, chord: HotkeyChord },
    /// Another app holds the chord.
    TakenByApp(HotkeyChord),
    /// Windows refused the chord, as it said.
    Refused { chord: HotkeyChord, reason: String },
    /// Refused so far, while the startup tries still run.
    Pending(HotkeyChord),
    /// Bound, and waiting for Hexway to hold the tray.
    WaitsForTray(HotkeyChord),
    /// Bound, and waiting for a screen in dock form.
    WaitsForDock(HotkeyChord),
    /// Bound, and waiting for the routine to be able to run.
    WaitsToRun(HotkeyChord),
    /// What it opens belongs to a module that is not added.
    NotAdded(Module),
    /// The Windows key is left to Windows, so the chord waits.
    WaitsForWindows,
    /// A global chord takes the line's key before the window or tool hears it.
    Shadowed { by: Holder, chord: HotkeyChord },
}

impl LineState {
    /// The state is one the person should look at.
    pub(in crate::ui) fn needs_attention(&self) -> bool {
        !matches!(
            self,
            LineState::Working
                | LineState::Pending(_)
                | LineState::WaitsForTray(_)
                | LineState::WaitsForDock(_)
                | LineState::WaitsToRun(_)
                | LineState::WaitsForWindows
                | LineState::NotAdded(_)
        )
    }
}

impl ShortcutLine {
    /// A rebindable line's chord setting.
    pub fn hotkey(&self) -> Option<HotkeySetting> {
        match &self.source {
            LineSource::Hotkey { hotkey, .. } => Some(*hotkey),
            LineSource::Table(_) | LineSource::Win(_) => None,
        }
    }

    /// The hotkey a rebindable line records.
    pub fn target(&self) -> Option<&HotkeyTarget> {
        match &self.source {
            LineSource::Hotkey { target, .. } => Some(target),
            LineSource::Table(_) | LineSource::Win(_) => None,
        }
    }
}
