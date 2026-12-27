//! What every status panel takes and asks: the pointer in the window's DIPs,
//! the keys it answers while it holds the focus, and what an input asks of
//! the application, from a repaint to closing and opening something else.

// -- Crate Imports --
use super::connection_view::RadioName;
use crate::render::LogicalPoint;
use crate::ui::hexboard::BoardAct;

/// A pointer event in the panel window's DIPs; the wheel's `delta` is
/// positive away from the person.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PanelPointer {
    Moved(LogicalPoint),
    Exited,
    Pressed(LogicalPoint),
    Released(LogicalPoint),
    /// The right button came up.
    Menu(LogicalPoint),
    Wheel { position: LogicalPoint, delta: i32 },
}

/// A key the panel answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKey {
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    Enter,
    Space,
    Tab { back: bool },
    Escape,
    /// Ctrl+C.
    Copy,
}

/// A transport command from the media panel or the quick settings' media
/// row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaPanelCommand {
    TogglePlayPause,
    Next,
    Previous,
    /// Seek to a position, in milliseconds from the start.
    Seek(u64),
}

/// One of Windows' own pages a status panel opens, where Hexway shows a
/// state it cannot set itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowsPage {
    /// Windows' own list of Wi-Fi networks.
    WifiList,
    /// A radio's page, for a radio Windows does not let Hexway set.
    RadioSettings(RadioName),
    Airplane,
    EnergySaver,
    PowerMode,
    DoNotDisturb,
    NightLight,
}

/// What the panel asks of the application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    /// Close, and open Hexway's settings on the calendar files.
    OpenCalendarSettings,
    /// The output's level, from 0 to 100, and its mute.
    SetVolume(u8),
    SetMuted(bool),
    /// The wheel over the volume row turned this many notches, positive
    /// away from the person: the level moves under the bar wheel's ear
    /// guard, never straight to a level read from a lagging feed.
    VolumeNotches(i32),
    /// A mixer session's level and mute, by its key.
    SetSessionVolume { key: u64, level: u8 },
    SetSessionMuted { key: u64, muted: bool },
    /// Read the per-app sessions while the mixer shows, or stop.
    Mixer(bool),
    /// Close, and open Windows' sound settings.
    OpenSoundSettings,
    /// Close, and open Hexway's settings on the quick settings page.
    OpenQuickSettingsSettings,
    /// Show the media panel in place of quick settings.
    ShowMedia,
    /// Send a session a transport command.
    Media { token: u64, command: MediaPanelCommand },
    /// Turn a radio on or off, as its tile asks.
    ToggleRadio(RadioName),
    /// Keep Bluetooth off, as the strip under the tiles asks.
    KeepBluetoothOff,
    /// Quiet mode on for an hour, or off; a focus session of the length
    /// chosen last, or its end: as their tiles ask.
    ToggleQuiet,
    ToggleFocus,
    /// Close, and open one of Windows' own pages.
    OpenWindowsPage(WindowsPage),
    /// Close, and switch to the session's player.
    GoToPlayer(u64),
    /// Close, and hand the tray icon `id` the gesture.
    TrayGesture { id: u64, gesture: crate::tray::TrayGesture },
    /// Close, and open the tray's settings.
    OpenTraySettings,
    /// Close, and open the history entry whose row has this key, or show it
    /// in its folder.
    OpenHistoryEntry(u64),
    ShowHistoryEntry(u64),
    /// Close, and open the still of the entry in the editor.
    EditHistoryEntry(u64),
    /// Copy the entry: its image, its colour or its measure, or the
    /// recording's file; the panel stays.
    CopyHistoryEntry(u64),
    CopyHistoryFile(u64),
    /// Star the colour of the entry, or take its star away.
    StarHistoryEntry(u64),
    /// Close, and open the history window.
    OpenHistoryWindow,
    /// Paste an item of the clipboard history, or its text alone when `plain`,
    /// then close.
    PasteHistoryItem { id: u64, plain: bool },
    /// Start keeping what is copied; the panel stays, for its list. `win_v` is
    /// the choice about Win+V, where it was offered.
    StartKeeping { win_v: Option<bool> },
    /// Do something with an item of the clipboard history, or with all of it.
    Board(BoardAct),
}

/// The result of one input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelOutcome {
    pub redraw: bool,
    pub dismiss: bool,
    pub action: Option<PanelAction>,
}

impl PanelOutcome {
    pub(in crate::ui) fn redraw(redraw: bool) -> PanelOutcome {
        PanelOutcome {
            redraw,
            ..PanelOutcome::default()
        }
    }

    /// Ask for `action`, repainting.
    pub(in crate::ui) fn asking(action: PanelAction) -> PanelOutcome {
        PanelOutcome {
            redraw: true,
            dismiss: false,
            action: Some(action),
        }
    }

    /// Close, asking for `action` when given.
    pub(in crate::ui) fn closing(action: Option<PanelAction>) -> PanelOutcome {
        PanelOutcome {
            redraw: false,
            dismiss: true,
            action,
        }
    }
}
