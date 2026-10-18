//! What the installer's window shows, as the application hands it down: the
//! program it belongs to, what the run does, the page, and the facts the
//! page's words need. Pure data; the application fills it from what it
//! found and what its worker reports.

/// Whose window it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallerProgram {
    Setup,
    Uninstaller,
}

/// What the run does: Setup's first page and its progress follow it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallerFlow {
    Install,
    Update,
    Repair,
    /// An older version over a newer one, behind a confirm.
    Older,
    Uninstall,
}

/// What a running Hexway is busy with that quitting it ends, the first that
/// applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    Routine,
    Trial,
    KeepOrRevert,
    Bluetooth,
}

/// What the pages say, found before the first one shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstallerFacts {
    /// The version Setup carries; the installed one for the uninstaller.
    pub version: String,
    /// The version installed now, for Setup.
    pub installed: Option<String>,
    /// The install folder, in full.
    pub folder: String,
    /// What the installed program takes, in bytes.
    pub size: u64,
    /// The drive the folder is on: `C:\`.
    pub drive: String,
    /// The bytes free there, when known.
    pub free: Option<u64>,
    /// The drive has less free than the install takes.
    pub space_short: bool,
    /// Setup runs elevated, and refuses.
    pub elevated: bool,
    /// An install stopped half way, and this one finishes it.
    pub unfinished: bool,
    /// A Hexway runs now.
    pub running: bool,
    /// The running Hexway holds the Windows taskbar's place, or the taskbar
    /// is hidden on the record.
    pub holding: bool,
    /// The folder of a Hexway that runs from elsewhere than the install.
    pub other_folder: Option<String>,
    /// Start with Windows is on and names another copy of Hexway.
    pub run_other: bool,
    /// Start with Windows is on and names this install.
    pub sign_in_this: bool,
    pub busy: Option<Busy>,
    /// A running Hexway's Bluetooth guard counts down: ending it may leave
    /// Bluetooth off, whatever line `busy` says.
    pub bluetooth_guard: bool,
    /// A download page to open exists.
    pub download_page: bool,
}

/// A step the progress line can name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressStep {
    Check,
    Copy,
    Close,
    StartMenu,
    Reopen,
    TaskbarBack,
    Remove,
    Recycle,
}

/// Why a run stopped and waits on the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunFailure {
    /// The running Hexway did not quit in time; nothing changed.
    NotQuitting,
    /// A file was held at the swap; the old Hexway runs again.
    InUse,
    /// The save point before the version change could not be written.
    SavePoint,
    DiskFull,
    /// Another failure; nothing was left half done.
    Other,
}

/// A run under way.
#[derive(Clone, Debug, PartialEq)]
pub struct RunProgress {
    pub steps: Vec<ProgressStep>,
    /// The step under way.
    pub index: usize,
    /// How far into that step, 0 to 1.
    pub fraction: f32,
    /// The first step from which the run can no longer be stopped.
    pub lock_from: usize,
    pub failure: Option<RunFailure>,
}

/// Why Hexway did not open at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotOpened {
    Blocked,
    /// Its file is gone, set aside by an antivirus.
    Removed,
}

/// What stood in the way of opening Hexway at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinishProblem {
    NotOpened(NotOpened),
    /// Setup's job refused to let it start Hexway outside it.
    Breakaway,
}

/// How a Setup run ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FinishCase {
    /// Hexway was opened again before this page.
    pub reopened: bool,
    /// A Hexway that would not quit was ended.
    pub ended: bool,
    /// A fresh install found settings from before.
    pub settings_found: bool,
    pub problem: Option<FinishProblem>,
}

/// Where the person's settings are after an uninstall.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsEnd {
    Kept,
    Recycled,
    /// The folders the Recycle Bin would not take, which stay.
    NotRecycled(Vec<String>),
}

/// What an uninstall did to the Windows taskbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskbarEnd {
    /// It had never been hidden: nothing is said.
    Unchanged,
    Back,
    /// It is back, but its auto-hide could not be put back as it was.
    AutoHideNotBack,
}

/// What an uninstall left as it was, beyond the settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LeftBehind {
    /// The install folder, when it stays: it holds files Hexway did not
    /// put there, or links it never follows.
    pub folder: Option<String>,
    /// Start with Windows runs another program, left alone.
    pub other_sign_in: bool,
}

/// The page shown.
#[derive(Clone, Debug, PartialEq)]
pub enum InstallerPage {
    /// The payload failed its check: nothing can be installed.
    Damaged,
    /// The page the run starts from: install, update, repair, older, or the
    /// uninstaller's.
    First,
    Progress(RunProgress),
    Finish(FinishCase),
    /// The uninstall's end.
    Done { settings: SettingsEnd, taskbar: TaskbarEnd, left: LeftBehind },
}

/// Everything the window draws from.
#[derive(Clone, Debug, PartialEq)]
pub struct InstallerModel {
    pub program: InstallerProgram,
    pub flow: InstallerFlow,
    pub page: InstallerPage,
    pub facts: InstallerFacts,
}
