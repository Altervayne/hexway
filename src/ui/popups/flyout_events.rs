//! What a window list surface answers and asks: the keys and pointer events
//! it takes, and what an input asks of the application, a choice, a close,
//! or a time to be woken for a confirm that arms.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::menu_action::MenuAction;
use crate::render::LogicalPoint;
use crate::ui::start::{StartKey, StartModifiers};

/// A key the surface answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlyoutKey {
    Up,
    Down,
    Home,
    End,
    Enter {
        repeat: bool,
    },
    EnterReleased,
    Escape,
    /// Text for a name field.
    Character(char),
    /// Any other key, for a name field first: the arrows, Home and End move
    /// the mark when the field leaves them.
    Field {
        key: StartKey,
        modifiers: StartModifiers,
    },
}

/// A pointer event in window DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FlyoutPointer {
    Moved(LogicalPoint),
    Exited,
    Pressed(LogicalPoint),
    Released(LogicalPoint),
    /// Wheel notches, positive away from the person.
    Wheel(i32),
}

/// What the application should do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlyoutChoice {
    Window(u64),
    CloseWindow(u64),
    App(u64),
    NewWindow(u64),
    Action(MenuAction),
    /// A toolbar button under a window's preview: the window, the button's
    /// id, and whether the preview closes after it.
    ThumbButton { window: u64, id: u32, dismiss: bool },
}

/// What one input asks of the application.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlyoutOutcome {
    pub redraw: bool,
    pub choice: Option<FlyoutChoice>,
    /// Close without choosing anything: the focus goes back.
    pub dismiss: bool,
    /// Wake then: a confirm arms.
    pub deadline: Option<Instant>,
    /// Read the clipboard for the name field.
    pub paste: bool,
    /// Shift was held at the choice, or at the click or key that opened its
    /// confirm.
    pub shift: bool,
}
