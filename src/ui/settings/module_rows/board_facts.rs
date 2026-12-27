//! What Hexboard's page knows of the clipboard history, and what it asks for
//! besides a change to Hexboard's file: whether copies are kept, which the
//! person answers and no other control changes, the pause, the clearing, and
//! an app to leave out.

// -- Crate Imports --
use crate::config::{Exclusion, HexboardSettings};
use crate::hexboard::AskedLimits;
use crate::ui::hexboard::BoardPause;

/// A row of Hexboard's page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum BoardRow {
    /// Whether copies are kept: turned on, it asks first.
    Keep,
    Hotkey,
    Opens,
    Images,
    Files,
    Formatting,
    Items,
    Age,
    Pause,
    Previews,
    /// Windows' own history: the way to its page while it is on, a note while
    /// it is off.
    WindowsOn,
    WindowsOff,
    WhileRunning,
    /// The apps left out, and the way to one more: the apps open now and a
    /// program's file, which `AddApp` reveals.
    Apps,
    AddApp,
    OpenApps,
    Browse,
    Clear,
    /// Whether Win+V opens Hexboard: under the shortcut, and on the Windows
    /// taskbar page beside the Windows key switches it needs.
    WinV,
}

/// How the clipboard history stands, for Hexboard's rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoardFacts {
    pub settings: HexboardSettings,
    /// Copies are kept, or would be if they were not paused.
    pub keeps: bool,
    /// Setup did not finish, so nothing is kept whatever is asked.
    pub setup_unfinished: bool,
    /// The pause under way, and when it ends, in words.
    pub paused: Option<(BoardPause, String)>,
    /// How many items are stored and their size; `None` until the list was
    /// read.
    pub stored: Option<(usize, u64)>,
    /// How many items wait for the person's answer in the panel before
    /// lowered limits remove them, and which limits those are.
    pub past_limits: Option<(usize, AskedLimits)>,
    pub exclusions: Vec<Exclusion>,
    /// Windows keeps a clipboard history of its own.
    pub windows_history: bool,
    /// The apps to leave out show; the window sets it, the application never
    /// does.
    pub adding: bool,
}

/// What Hexboard's page asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardAction {
    /// The person's answer to whether copies are kept.
    Keep(bool),
    /// Pause, or resume with `None`.
    Pause(Option<BoardPause>),
    /// Remove every item but the pinned ones.
    Clear,
    /// Keep nothing more from `program`, shown as `app`.
    LeaveOut { program: String, app: String },
    /// Pick the program to leave out.
    BrowseProgram,
}
