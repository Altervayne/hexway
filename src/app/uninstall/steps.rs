//! The uninstall's order, apart from Windows and the disk, over hands a test
//! can fake. Nothing changes until every Hexway has quit and the Windows
//! taskbar is back: a Hexway that will not quit, one that records or holds
//! work not saved, or one that still holds the taskbar, stops it there. A
//! taskbar not free yet, or whose auto-hide Windows does not confirm, stops it
//! twice at most, so nobody is kept from uninstalling. Then the kept takeover
//! is cleared, so a stop further on still leaves it off; the sign-in start goes
//! when it names this copy; Hexboard's recording is turned off, so an install
//! this uninstall fails to take away, or a later one, asks before it records;
//! the program files, modules' included, a Setup an update downloaded, the
//! shortcuts that still name this install, the data folders when the person
//! asked for that (Hexway's, then each module's, whose settings Hexway writes
//! too), the Installed apps entry, when it names this install, and the record
//! last, the entry put back when the record will not go: the uninstaller acts
//! only on a folder its record names, so a stop always leaves both, to run it
//! again from Installed apps. Every step succeeds on what is already gone. A data folder the Recycle Bin
//! refuses stays, named, and the rest goes on.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::taskbar_stops::TaskbarNotBack;
use crate::app::quit_programs::ProgramsQuit;
use crate::app::takeover::Settled;
use crate::config::product_folder_names;
use crate::ui::Busy;

/// What happens to the person's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UninstallChoice {
    KeepSettings,
    /// Hexway's and each module's data folders go to the Recycle Bin, whole.
    RemoveSettings,
}

/// A step that can fail after something changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UninstallStep {
    ClearTakeover,
    SignInStart,
    ProgramFiles,
    Shortcut,
    Record,
    AppsEntry,
}

/// Why an uninstall stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UninstallStop {
    /// This copy of Hexway is not the installed one.
    NotInstalled,
    /// Another setup or uninstaller is running.
    SetupRunning,
    /// A Hexway did not quit in time: nothing was changed.
    HexwayRunning,
    /// A Hexway's process cannot be watched closing (it runs elevated):
    /// none was asked to quit, and nothing was changed.
    HexwayUnwatched,
    /// One records, exports a video or holds edits not saved: it runs on,
    /// and nothing was changed.
    Unsaved(Busy),
    /// A Hexway still holds the Windows taskbar: nothing was changed.
    HolderRuns,
    /// Another Hexway task is still putting the Windows taskbar back, past
    /// the wait for it: nothing was changed, and it can run again.
    TaskbarBusy,
    /// Windows did not confirm the taskbar's auto-hide put back: nothing was
    /// removed, and it can run again.
    TaskbarUnchecked,
    Failed { step: UninstallStep, reason: String },
}

/// Where the person's settings are afterwards.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SettingsLeft {
    #[default]
    Kept,
    Recycled,
    /// The folders the Recycle Bin would not take, still in place.
    NotRecycled(Vec<PathBuf>),
}

/// What an uninstall did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UninstallReport {
    /// `None` when it ran to its end.
    pub stopped: Option<UninstallStop>,
    /// What settling the taskbar's record did, when there was one to read.
    pub taskbar: Option<Settled>,
    /// A sign-in start naming another program, left alone.
    pub other_sign_in: Option<String>,
    /// Why the sign-in task could not be checked: it may remain.
    pub sign_in_unchecked: Option<String>,
    /// Why Hexboard's recording could not be turned off in its settings.
    pub recording_on: Option<String>,
    pub settings: SettingsLeft,
    /// Names in the install record that are not bare, never acted on.
    pub refused_names: Vec<String>,
    /// Links inside the install folder, never followed, left as they are.
    pub links_left: Vec<PathBuf>,
    /// The install folder, when it stays: it holds files of the person's
    /// own, or the uninstaller could not move itself out.
    pub folder_left: Option<PathBuf>,
    /// The install folder goes once the uninstaller has ended, by its copy
    /// in `%TEMP%`.
    pub folder_scheduled: bool,
}

/// What became of the install folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum FolderEnd {
    Gone,
    /// It goes once the uninstaller has ended.
    Scheduled,
    /// It stays, here.
    Stays(PathBuf),
}

impl UninstallReport {
    /// A report of an uninstall that stopped before it changed anything.
    pub(super) fn stopped_before(stop: UninstallStop) -> UninstallReport {
        UninstallReport { stopped: Some(stop), ..UninstallReport::default() }
    }

    /// Whether settings that say to record stay on this PC.
    pub(super) fn still_recording(&self) -> bool {
        self.recording_on.is_some() && self.settings != SettingsLeft::Recycled
    }

    fn failed(mut self, step: UninstallStep, reason: String) -> UninstallReport {
        self.stopped = Some(UninstallStop::Failed { step, reason });
        self
    }
}

/// Where one of Hexway's shortcuts is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LinkPlace {
    StartMenu,
    Desktop,
}

/// The names the install record lists for removal, the uninstaller's own
/// known names among them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ProgramNames {
    pub(super) files: Vec<String>,
    pub(super) shortcuts: Vec<(LinkPlace, String)>,
    pub(super) refused: Vec<String>,
}

/// What the sign-in start was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SignInStart {
    Removed,
    Absent,
    /// It names another program, here its command.
    Another(String),
    /// The task could not be checked, for this reason, and may remain; the
    /// `Run` value was still handled, and names another program when this
    /// holds its command.
    Unchecked { reason: String, other: Option<String> },
}

/// Where a product's data folder is: under `%LOCALAPPDATA%` or `%APPDATA%`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DataFolder {
    Local,
    Roaming,
}

/// What each step asks of Windows and the disk.
pub(super) trait UninstallHands {
    fn read_names(&mut self) -> ProgramNames;
    /// Ask every running Hexway to quit and wait for them.
    fn quit_running_hexways(&mut self) -> ProgramsQuit;
    fn settle_taskbar(&mut self) -> Option<Settled>;
    /// Settle it once, with no wait, when the Hexway that held it is gone.
    fn settle_taskbar_once(&mut self) -> Option<Settled>;
    fn clear_kept_takeover(&mut self) -> Result<(), String>;
    /// Remove the sign-in start when it names this copy.
    fn remove_sign_in_start(&mut self) -> Result<SignInStart, String>;
    /// Turn off Hexboard's recording in its settings, kept or not; one that
    /// cannot be turned off stops nothing, and is said.
    fn forget_recording(&mut self) -> Result<(), String>;
    /// The running uninstaller's own file name, moved aside last.
    fn own_program(&self) -> String;
    fn remove_program_file(&mut self, name: &str) -> Result<(), String>;
    /// Remove the copies a setup staged of `names`, and their emptied
    /// folders; a staging folder that is a link is left, and returned.
    fn remove_staged_copies(&mut self, names: &[String]) -> Result<Vec<PathBuf>, String>;
    /// Remove a downloaded Setup.
    fn clear_update(&mut self);
    /// Remove the shortcut `name` in `place` when it names this install.
    fn remove_shortcut(&mut self, place: LinkPlace, name: &str) -> Result<(), String>;
    /// Send `product`'s folder in `place` to the Recycle Bin; its path when
    /// it stays.
    fn recycle(&mut self, place: DataFolder, product: &str) -> Result<(), PathBuf>;
    fn remove_record(&mut self) -> Result<(), String>;
    fn remove_apps_entry(&mut self) -> Result<(), String>;
    /// Put back the entry `remove_apps_entry` took away.
    fn restore_apps_entry(&mut self) -> Result<(), String>;
    fn move_own_program_aside(&mut self);
    /// Remove the emptied install folder.
    fn remove_install_folder(&mut self) -> FolderEnd;
}

/// Uninstall through `hands` with nobody to ask: a stop for the taskbar is
/// tried once more at once, and that try goes on.
pub(super) fn run_steps_unasked(hands: &mut impl UninstallHands, choice: UninstallChoice) -> UninstallReport {
    let report = run_steps(hands, choice, TaskbarNotBack::Stops);
    match report.stopped {
        Some(UninstallStop::TaskbarBusy | UninstallStop::TaskbarUnchecked) => run_steps(hands, choice, TaskbarNotBack::GoesOn),
        _ => report,
    }
}

/// Uninstall through `hands`, the settings as `choice` says, a taskbar not
/// back yet doing as `not_back` says.
pub(super) fn run_steps(hands: &mut impl UninstallHands, choice: UninstallChoice, not_back: TaskbarNotBack) -> UninstallReport {
    let names = hands.read_names();
    let mut report = UninstallReport { refused_names: names.refused.clone(), ..UninstallReport::default() };
    report.stopped = match hands.quit_running_hexways() {
        ProgramsQuit::Ended => None,
        ProgramsQuit::StillRunning => Some(UninstallStop::HexwayRunning),
        ProgramsQuit::Unwatched => Some(UninstallStop::HexwayUnwatched),
        ProgramsQuit::Busy(busy) | ProgramsQuit::Held(busy) => Some(UninstallStop::Unsaved(busy)),
    };
    if matches!(report.stopped, Some(UninstallStop::HexwayRunning | UninstallStop::Unsaved(_))) {
        // One of those asked may have ended holding the taskbar.
        report.taskbar = hands.settle_taskbar_once();
    }
    if report.stopped.is_some() {
        return report;
    }
    report.taskbar = hands.settle_taskbar();
    let stops = not_back == TaskbarNotBack::Stops;
    report.stopped = match report.taskbar {
        Some(Settled::HolderRuns) => Some(UninstallStop::HolderRuns),
        Some(Settled::LockHeld) if stops => Some(UninstallStop::TaskbarBusy),
        Some(Settled::Restored { checked: false }) if stops => Some(UninstallStop::TaskbarUnchecked),
        _ => None,
    };
    if report.stopped.is_some() {
        return report;
    }
    if let Err(reason) = hands.clear_kept_takeover() {
        return report.failed(UninstallStep::ClearTakeover, reason);
    }
    match hands.remove_sign_in_start() {
        Ok(SignInStart::Another(command)) => report.other_sign_in = Some(command),
        Ok(SignInStart::Unchecked { reason, other }) => {
            report.sign_in_unchecked = Some(reason);
            report.other_sign_in = other;
        }
        Ok(SignInStart::Removed | SignInStart::Absent) => {}
        Err(reason) => return report.failed(UninstallStep::SignInStart, reason),
    }
    // A record that cannot be removed goes on naming Hexboard: the next Setup
    // over it must find no yes from before.
    report.recording_on = hands.forget_recording().err();
    let own = hands.own_program();
    let files = names.files.iter();
    let removed = files
        .filter(|name| !name.eq_ignore_ascii_case(&own))
        .try_for_each(|name| hands.remove_program_file(name))
        .and_then(|()| hands.remove_staged_copies(&names.files));
    match removed {
        Ok(links) => report.links_left = links,
        Err(reason) => return report.failed(UninstallStep::ProgramFiles, reason),
    }
    hands.clear_update();
    if let Err(reason) = names.shortcuts.iter().try_for_each(|(place, name)| hands.remove_shortcut(*place, name)) {
        return report.failed(UninstallStep::Shortcut, reason);
    }
    if choice == UninstallChoice::RemoveSettings {
        let places = |product| [DataFolder::Local, DataFolder::Roaming].map(|place| (place, product));
        let refused: Vec<PathBuf> =
            product_folder_names().flat_map(places).filter_map(|(place, product)| hands.recycle(place, product).err()).collect();
        report.settings = if refused.is_empty() { SettingsLeft::Recycled } else { SettingsLeft::NotRecycled(refused) };
    }
    if let Err(reason) = hands.remove_apps_entry() {
        return report.failed(UninstallStep::AppsEntry, reason);
    }
    if let Err(reason) = hands.remove_record() {
        let lost = hands.restore_apps_entry().err().map(|lost| format!("hexway: the Installed apps entry is gone too: {lost}"));
        let reasons: Vec<String> = std::iter::once(reason).chain(lost).collect();
        return report.failed(UninstallStep::Record, reasons.join("; "));
    }
    hands.move_own_program_aside();
    match hands.remove_install_folder() {
        FolderEnd::Gone => {}
        FolderEnd::Scheduled => report.folder_scheduled = true,
        FolderEnd::Stays(folder) => report.folder_left = Some(folder),
    }
    report
}
