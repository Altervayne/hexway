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

/// What a running Hexway is busy with, the first that applies: what a quit
/// waits for, then what it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    /// A recording, which the person stops first.
    Recording,
    /// A Hexsnap editor exporting a video.
    Exporting,
    /// A Hexsnap editor with edits not saved.
    UnsavedEdit,
    Routine,
    Trial,
    KeepOrRevert,
    Bluetooth,
}

pub use super::folder_refusal::{FolderRefusal, FolderRefused};
pub use super::tools_page::ModuleOffer;
pub use super::uninstall_end::{LeftBehind, SettingsEnd, TaskbarEnd};

/// What the pages say, found before the first one shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstallerFacts {
    /// The version Setup carries; the installed one for the uninstaller.
    pub version: String,
    /// The version installed now, for Setup.
    pub installed: Option<String>,
    /// The installed Hexway is the version Setup carries, from another
    /// build: Setup updates it.
    pub other_build: bool,
    /// The install folder, in full.
    pub folder: String,
    /// The folder shown is Setup's own default.
    pub folder_default: bool,
    /// Why the last folder picked, or the one shown, cannot hold Hexway.
    pub refused: Option<FolderRefused>,
    /// The install's record lists a Start menu entry, and a desktop
    /// shortcut: what a repair offers ticked.
    pub start_menu_recorded: bool,
    pub desktop_recorded: bool,
    /// One of Hexway's shortcuts is there, for the uninstaller's first line.
    pub shortcuts_there: bool,
    /// The folder Hexway is installed in, when its drive cannot be reached.
    pub unreachable: Option<String>,
    /// What the installed program takes, in bytes.
    pub size: u64,
    /// The drive the folder is on: `C:\`.
    pub drive: String,
    /// The bytes free there, when known.
    pub free: Option<u64>,
    /// The drive has less free than the install takes.
    pub space_short: bool,
    /// Hexway itself started Setup, for an update.
    pub updating: bool,
    /// What the install's record says of looking for updates; none when no
    /// Setup asked yet.
    pub updates_answer: Option<bool>,
    /// The version kept beside the installed one, which has not proved itself
    /// since its update: it can be put back.
    pub way_back: Option<String>,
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
    /// Hexboard's clipboard history is on this PC.
    pub history_there: bool,
    /// Hexway's own copies of files on its shelf are on this PC.
    pub copies_there: bool,
    pub busy: Option<Busy>,
    /// A running Hexway's Bluetooth guard counts down: ending it may leave
    /// Bluetooth off, whatever line `busy` says.
    pub bluetooth_guard: bool,
    /// A download page to open exists.
    pub download_page: bool,
    /// The modules Setup carries, in the order the modules page shows
    /// them; none hides the page.
    pub modules: Vec<ModuleOffer>,
}

/// A step the progress line can name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressStep {
    Check,
    Copy,
    Close,
    /// From here the run can no longer stop: the files swap, then the
    /// shortcuts are added, updated, or none.
    Shortcuts,
    ShortcutsUpdate,
    Placing,
    Reopen,
    TaskbarBack,
    Remove,
    Recycle,
}

impl ProgressStep {
    /// Whether the run can no longer stop from this step.
    pub fn commits(self) -> bool {
        matches!(self, ProgressStep::Shortcuts | ProgressStep::ShortcutsUpdate | ProgressStep::Placing)
    }
}

/// Why a run stopped and waits on the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunFailure {
    /// The running Hexway did not quit in time; nothing changed.
    NotQuitting,
    /// It records, exports a video or holds edits not saved: it runs on.
    Unsaved(Busy),
    /// One with such work answers nothing, a second time in a row.
    NotAnswering(Busy),
    /// An update met a Hexway busy with something no quit waits for.
    Busy(Busy),
    /// Hexway runs from the install in another session of this account.
    OtherSession,
    /// A program of the install may run where Windows does not say.
    MaybeRunning,
    /// The version an update installed ended before it had started.
    DoesNotStart,
    /// The version before is back in its place; whether it opened.
    WentBack { opened: bool },
    /// It could not be put back.
    NotPutBack,
    /// Another task still puts the taskbar back, or Windows did not confirm it.
    TaskbarBusy { goes_on_next: bool },
    TaskbarUnchecked { goes_on_next: bool },
    /// A file was held at the swap; the old Hexway runs again.
    InUse,
    /// The save point before the version change could not be written.
    SavePoint,
    DiskFull,
    /// Another failure; nothing was left half done.
    Other,
    /// An uninstall stopped with Hexboard's recording still on in its settings.
    OtherStillRecording,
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

/// Why a Setup that Hexway started has nothing to update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoUpdate {
    /// This version is installed already.
    Same,
    /// The installed one is newer.
    Newer,
    NotInstalled,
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

/// Why a shortcut a run meant to write is missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkMissing {
    /// Windows denied the write, as Controlled folder access does.
    Blocked,
    /// Another failure, or Windows named no folder for it.
    Failed,
}

/// The shortcuts a run meant to write and could not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LinksMissing {
    pub start_menu: Option<LinkMissing>,
    pub desktop: Option<LinkMissing>,
}

/// What the person asked of a module that is part of Hexway's own program and
/// that the run could not do; the install stands without it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModulesUndone {
    /// A module they ticked is not added.
    pub not_added: bool,
    /// The clipboard history they asked to delete is still there, whole or in
    /// part.
    pub history_left: bool,
    /// It is behind a link, which no run follows.
    pub history_linked: bool,
    /// Hexboard, listed by an install that stopped halfway, is left out by a
    /// run that did not ask about it.
    pub left_out: bool,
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
    pub missing: LinksMissing,
    /// Hexway has no Start menu entry: a start Setup could not make points
    /// to its folder instead.
    pub no_start_entry: bool,
    pub modules: ModulesUndone,
}

/// The page shown.
#[derive(Clone, Debug, PartialEq)]
pub enum InstallerPage {
    /// The payload failed its check: nothing can be installed.
    Damaged,
    /// The installed version has not started since its update, and the one
    /// before is still kept: put it back, or go on.
    WayBack,
    /// Hexway asked for an update that Setup has nothing to do for.
    NoUpdate(NoUpdate),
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
