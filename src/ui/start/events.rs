//! What Start takes in and gives back: its keys and pointer events, in its own
//! vocabulary so `ui` never names a platform type, and the outcome of each.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::config::TileTarget;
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
    Paste,
}

/// A keyboard interaction: a character for the query, or a command key going
/// down or coming up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartKeyEvent {
    Character(char),
    Pressed {
        key: StartKey,
        shift: bool,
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

/// A pointer interaction in Start-local DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StartPointerEvent {
    Moved {
        position: LogicalPoint,
    },
    Exited,
    Pressed {
        position: LogicalPoint,
        button: StartButton,
    },
    Released {
        position: LogicalPoint,
        button: StartButton,
    },
    Wheel {
        delta: i32,
    },
    CaptureLost,
}

// ############
// # Outcomes #
// ############

/// What an activation runs.
#[derive(Clone, Debug, PartialEq)]
pub enum StartRun {
    Open { target: TileTarget, label: String },
    Quick(QuickAction),
    Copy(String),
}

/// What one input asks of the application.
#[derive(Clone, Debug, PartialEq)]
pub enum StartAction {
    None,
    /// Close with the fade.
    Close,
    /// Run it and close with the fade; the run starts with the fade.
    Run(StartRun),
    /// Paste the clipboard's text into the query.
    Paste,
    /// A tile this build cannot run (a quick command or a routine); Start stays.
    CannotRun(String),
}

/// The result of one input: whether to draw, what to do, and the next moment
/// Start wants to be woken (an inline confirm arming).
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
