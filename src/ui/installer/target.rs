//! What can be pointed at, focused and activated in the installer's window,
//! and what activating it asks the application to do.

/// A footer button, by what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ButtonId {
    /// Starts the run: Install, Update or Repair.
    Begin,
    /// Opens the confirm before an older version goes in.
    Anyway,
    Cancel,
    Close,
    Finish,
    TryAgain,
    /// Opens the confirm before a Hexway that will not quit is ended.
    End,
    DownloadPage,
    /// Uninstalls, or opens the confirm when the settings go too.
    Uninstall,
    OpenFolder,
    OpenTaskbarSettings,
}

/// A checkbox, by what it chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum CheckId {
    StartWithWindows,
    OpenNow,
    RemoveSettings,
}

/// A place in the window that answers the pointer or the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Target {
    Minimize,
    Close,
    Button(ButtonId),
    ConfirmYes,
    ConfirmNo,
    Check(CheckId),
    /// The info button that opens the sheet under its row.
    Info,
    /// Try again after a refusal under its line.
    TryAgainSpace,
    /// The language switch's option at this index.
    Language(usize),
}

impl Target {
    /// Whether Enter acts on it when it has the focus; Enter on anything
    /// else is the page's primary button.
    pub(in crate::ui) fn is_button(self) -> bool {
        matches!(
            self,
            Target::Button(_) | Target::ConfirmYes | Target::ConfirmNo | Target::Info | Target::TryAgainSpace
        )
    }
}

/// What the application does for an input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallerAction {
    None,
    Minimize,
    /// Run the page's flow; `start_with_windows` is the fresh install's box.
    Begin { start_with_windows: bool },
    /// Stop the run under way and put everything back, or give up on a
    /// failed one, then close.
    Stop,
    /// Close the window: nothing runs.
    Leave,
    TryAgain,
    /// End the Hexway that would not quit.
    EndHexway,
    /// Close, and open Hexway when `open_now`.
    Finish { open_now: bool },
    RecheckSpace,
    OpenDownloadPage,
    OpenFolder,
    OpenTaskbarSettings,
    Uninstall { remove_settings: bool },
    /// Show the window in the language with this tag.
    Language(String),
}
