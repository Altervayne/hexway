//! What Start takes in: its keys and pointer events, in its own vocabulary so
//! `ui` never names a platform type.

// -- Crate Imports --
use crate::render::LogicalPoint;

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
    Insert,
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
