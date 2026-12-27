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
    /// Puts back the version from before an update that does not start.
    PutBack,
    /// From the page that offers it to the first page.
    GoOn,
    DownloadPage,
    /// Uninstalls, or opens the confirm when the settings go too.
    Uninstall,
    OpenFolder,
    OpenTaskbarSettings,
    /// A fresh install in the default folder, when the installed one cannot
    /// be reached.
    InstallAgain,
    /// From the first page to the modules page, when the flow meets it.
    Next,
    /// From the modules page back to the first page.
    Back,
    /// From an update's or a repair's first page to the modules page.
    ChangeTools,
}

/// A checkbox, by what it chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum CheckId {
    StartMenu,
    Desktop,
    StartWithWindows,
    OpenNow,
    /// Hexway looks for updates.
    LookForUpdates,
    RemoveSettings,
    /// Delete the clipboard history Hexboard left on this PC.
    DeleteHistory,
    /// The box of the carried module at this index.
    Module(usize),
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
    /// The folder line's buttons.
    DefaultFolder,
    ChangeFolder,
    /// The licence line's button.
    ReadLicence,
    /// The language switch's option at this index.
    Language(usize),
}

impl Target {
    /// Whether Enter acts on it when it has the focus; Enter on anything
    /// else is the page's primary button.
    pub(in crate::ui) fn is_button(self) -> bool {
        matches!(
            self,
            Target::Button(_)
                | Target::ConfirmYes
                | Target::ConfirmNo
                | Target::Info
                | Target::TryAgainSpace
                | Target::DefaultFolder
                | Target::ChangeFolder
                | Target::ReadLicence
        )
    }

    /// Whether it sits in the body, which scrolls and clips it.
    pub(in crate::ui) fn in_body(self) -> bool {
        matches!(
            self,
            Target::Check(_)
                | Target::Info
                | Target::TryAgainSpace
                | Target::DefaultFolder
                | Target::ChangeFolder
                | Target::ReadLicence
        )
    }
}

/// What the application does for an input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallerAction {
    None,
    Minimize,
    /// Run the page's flow with the first page's boxes: Start with Windows
    /// on a fresh install, the two shortcuts on a fresh install and a
    /// repair; each carried module's box, bit by bit in the facts' order;
    /// whether the clipboard history left on this PC goes; and whether Hexway
    /// looks for updates, when the page asked.
    Begin {
        start_with_windows: bool,
        start_menu: bool,
        desktop: bool,
        modules: u32,
        delete_history: bool,
        look_for_updates: Option<bool>,
    },
    /// Show Windows' folder picker, titled so.
    ChangeFolder { title: String },
    /// Put Setup's own folder back.
    DefaultFolder,
    /// A fresh install in the default folder.
    InstallAgain,
    /// Stop the run under way and put everything back, or give up on a
    /// failed one, then close.
    Stop,
    /// Close the window: nothing runs.
    Leave,
    TryAgain,
    /// End the Hexway that would not quit.
    EndHexway,
    /// Put back the version from before the update.
    PutBack,
    /// Leave the kept version where it is and show the first page.
    GoOn,
    /// Close, and open Hexway when `open_now`.
    Finish { open_now: bool },
    RecheckSpace,
    OpenDownloadPage,
    /// Show the licence this Setup carries.
    ReadLicence,
    OpenFolder,
    OpenTaskbarSettings,
    Uninstall { remove_settings: bool },
    /// Show the window in the language with this tag.
    Language(String),
}
