//! What Start takes in and gives back: its keys and pointer events, in its own
//! vocabulary so `ui` never names a platform type, and the outcome of each.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::commands::{AskAnswer, RunAsk};
use crate::config::{LayoutEdit, TileTarget};
use crate::render::LogicalPoint;
use crate::ui::widget::QuickAction;

// #########
// # Input #
// #########

/// A command key, in Start's own vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartKey {
    Escape,
    Enter,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Tab,
    Backspace,
    Delete,
    SelectAll,
    /// Ctrl+C, Ctrl+X and Ctrl+V.
    Copy,
    Cut,
    Paste,
    /// F2.
    Rename,
    /// The context-menu key, or Shift+F10.
    ContextMenu,
    /// Ctrl+Z.
    Undo,
    /// Ctrl+Y, or Ctrl+Shift+Z.
    Redo,
    /// Ctrl+Plus and Ctrl+Minus.
    Bigger,
    Smaller,
    /// Ctrl+Space.
    Select,
    /// Ctrl+F, or F3.
    Find,
}

/// The keys held with a key or a pointer button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StartModifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
}

/// A keyboard interaction: a character for the query, or a command key going
/// down or coming up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartKeyEvent {
    Character(char),
    Pressed {
        key: StartKey,
        modifiers: StartModifiers,
        /// The keyboard's auto-repeat of a key already down.
        repeat: bool,
    },
    Released(StartKey),
}

/// A pointer button. Middle-click opens a tile as a click does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartButton {
    Primary,
    Middle,
    Secondary,
}

/// A pointer interaction in Start-local DIPs. A captured drag reports
/// positions outside Start too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StartPointerEvent {
    Moved { position: LogicalPoint },
    Exited,
    Pressed {
        position: LogicalPoint,
        button: StartButton,
        modifiers: StartModifiers,
        /// A pen or a finger rather than a mouse: a still hold means edit.
        touch: bool,
    },
    Released {
        position: LogicalPoint,
        button: StartButton,
        modifiers: StartModifiers,
    },
    Wheel {
        delta: i32,
        control: bool,
    },
    CaptureLost,
}

// ############
// # Outcomes #
// ############

/// What an activation runs.
#[derive(Clone, Debug, PartialEq)]
pub enum StartRun {
    /// `record` names the tile it comes from, whose trust a path or a URL
    /// is checked against.
    Open {
        target: TileTarget,
        label: String,
        record: Option<String>,
    },
    /// As administrator: Windows asks first.
    OpenElevated {
        target: TileTarget,
        label: String,
        record: Option<String>,
    },
    /// The folder a program is in, with the program selected.
    OpenLocation {
        path: String,
        label: String,
    },
    Quick(QuickAction),
    /// Restart or Shut down chosen with Shift: advanced startup, or a full
    /// shutdown.
    ShiftedPower(QuickAction),
    Copy(String),
    /// A quick command or a routine, by its target.
    Command {
        target: TileTarget,
        label: String,
    },
    /// Switch to an open window, by the application's id for it.
    SwitchTo(u64),
    /// Launch an open app again, by its group.
    NewWindow(u64),
}

/// What one input asks of the application.
#[derive(Clone, Debug, PartialEq)]
pub enum StartAction {
    None,
    /// The hive `hive` shows `icon`, or its monogram again.
    HiveIcon {
        hive: String,
        icon: Option<(crate::config::TileIcon, crate::config::IconShape)>,
    },
    /// Close with the fade.
    Close,
    /// Run it and close with the fade; the run starts with the fade.
    Run(StartRun),
    /// Paste the clipboard's text into the field open, or the query.
    Paste,
    /// Put this text on the clipboard: a field's Copy or Cut. Start stays.
    CopyText(String),
    /// A routine that cannot run: one of its steps cannot be read. Start stays.
    CannotRun(String),
    /// The ask before a run was answered.
    Asked {
        ask: RunAsk,
        answer: AskAnswer,
    },
    /// The ask before a run was cancelled: nothing runs, and Start stays.
    AskCancelled(StartRun),
    /// Open the system's Open dialog to pick a picture for the picker.
    PickPicture,
    /// Change the layout, as one step.
    Edit(LayoutEdit),
    /// Point the tile `record` at the app now listed for its program.
    UpdateTile { record: String },
    Undo,
    Redo,
    /// Save the changes a failed save left unsaved.
    RetrySave,
    /// Turn Lock Start layout on or off.
    LockLayout(bool),
    /// Put a quick command or routine on the side panel, or take it off, as
    /// one step of Start's history.
    Side(SideChange),
    /// Change the side panel as Start shows it.
    SidePanel(super::SideAction),
    /// Pick a file or folder with the system's Open dialog and pin it as a
    /// tile on `page`.
    PinPath { kind: PathKind, page: usize },
    /// Make a quick command or a routine in Hexway's settings; made from a
    /// page, it lands there as a tile once it is whole.
    Create {
        what: Creation,
        page: Option<usize>,
    },
    /// Show this alias, as `normalize_alias` makes it, or the Windows name
    /// with `None`: one step of Start's history.
    AccountName(Option<String>),
    /// Show this picture of the person's own, or the Windows account
    /// picture with `None`: one step of Start's history. A pick in the
    /// account's picker (`picked`) says nothing in the footer while it is
    /// open; the menu's "Use my Windows picture" says so.
    AccountPicture {
        picture: Option<crate::config::AccountPicture>,
        picked: bool,
    },
    /// The account's picker opened, walks its own picks, or closed.
    AccountPicker(AccountPickerEvent),
    /// Open the editor window on this routine or quick command.
    EditRecord(TileTarget),
    /// Rename the routine or quick command a tile at `item`, or a side panel
    /// item, runs: the record itself, the tile's own label let go, as one
    /// step of Start's history.
    RenameRecord {
        target: TileTarget,
        item: Option<crate::config::ItemAddress>,
        name: String,
    },
    /// Stop the routine run under way.
    StopRoutine,
    /// Read an app's jump list again, run one of its items, or take one off.
    Jump(super::JumpAsk),
}

/// What happened in the account's picker that its steps follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountPickerEvent {
    Opened,
    /// Ctrl+Z and Ctrl+Y: they walk the picker's own picks, nothing else.
    Undo,
    Redo,
    /// Done: its picks stay.
    Kept,
    /// Esc: its picks go from the history, as if never made.
    Cancelled,
}

/// What the Open dialog picks for a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    File,
    Folder,
}

/// A change to the side panel from a result's menu: a quick command or
/// routine put at its end, or every item that runs it taken off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SideChange {
    Add(TileTarget),
    Remove(TileTarget),
}

/// What "New ..." makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Creation {
    QuickCommand,
    Routine,
}

/// The result of one input: whether to draw, what to do, and the next moment
/// Start wants to be woken (an inline confirm arming, a drag's dwell).
#[derive(Clone, Debug, PartialEq)]
pub struct StartOutcome {
    pub redraw: bool,
    pub action: StartAction,
    pub deadline: Option<Instant>,
}

impl StartOutcome {
    pub(super) fn unchanged() -> StartOutcome {
        StartOutcome {
            redraw: false,
            action: StartAction::None,
            deadline: None,
        }
    }

    pub(super) fn redraw(redraw: bool) -> StartOutcome {
        StartOutcome {
            redraw,
            ..StartOutcome::unchanged()
        }
    }

    pub(super) fn action(action: StartAction) -> StartOutcome {
        StartOutcome {
            redraw: true,
            action,
            deadline: None,
        }
    }
}
