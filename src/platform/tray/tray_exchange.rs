//! What passes between the UI and the tray thread: the live tray handed to
//! the UI, the orders the UI leaves, and why taking the role can fail.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};
use std::sync::Arc;

// -- Crate Imports --
use super::tray_facts::TrayIconCopy;
use crate::tray::{LiveIcon, PromotedEntry};

/// The live tray, as handed to the UI.
#[derive(Clone, Debug, Default)]
pub(crate) struct TraySnapshot {
    /// Whether the tray thread still holds the role: false once it let go,
    /// for whatever reason.
    pub(crate) held: bool,
    pub(crate) icons: Vec<LiveIcon<Arc<TrayIconCopy>>>,
    /// Windows' own list, as read when the role was taken or last asked.
    pub(crate) promoted: Vec<PromotedEntry>,
}

/// What the UI asks of the tray thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrayOrder {
    /// Remove every icon whose owner is gone.
    Prune,
    /// Energy saver began or ended: animated icons step more slowly.
    SetCalm(bool),
    /// Read Windows' own list again.
    ReadPromoted,
    /// The app changed Explorer's taskbar: look at the tray windows now and
    /// twice more, so Hexway's ends up first.
    LookAgain,
    /// Ask the windows left in `TrayShared::asks` to send their badges again.
    AskBadges,
    /// Explorer's tray names no window for the taskbar list's calls: stop
    /// naming Hexway's, so no app's badge is taken that cannot be passed on.
    BadgesOff,
    /// Give the role back.
    GiveBack,
}

/// Taking the role failed.
#[derive(Debug)]
pub(crate) enum TrayError {
    /// The tray window could not be made (a Win32 error code).
    WindowsFailed(u32),
    /// A thread could not start, or the tray window never came.
    ThreadFailed,
}

impl Display for TrayError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            TrayError::WindowsFailed(code) => write!(formatter, "the tray window was not made (win32 error 0x{code:08X})"),
            TrayError::ThreadFailed => formatter.write_str("the tray thread did not start"),
        }
    }
}
