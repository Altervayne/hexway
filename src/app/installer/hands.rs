//! What the install's order asks of Windows and the disk, step by step, and
//! what each step answers. `SystemHands` does it on this PC; the tests answer
//! as they are told.

// -- Crate Imports --
use super::job::LinksWritten;
use super::sign_in::SignIn;
use crate::config::VersionChange;
use crate::ui::{Busy, FinishProblem, FolderRefusal, ModulesUndone, ProgressStep, RunFailure};

/// What the person answered a failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    TryAgain,
    /// End the Hexway that will not quit.
    End,
    /// Put the version from before the update back.
    PutBack,
    /// Give up: everything stays as it was.
    Stop,
}

/// What asking the running Hexways to quit came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum QuitAnswer {
    Ended,
    StillRunning,
    /// One holds work not saved, or records: it runs on.
    Busy(Busy),
    /// One holds such work and answers nothing.
    Hung(Busy),
    /// The person stopped the run before any of them quit.
    Cancelled,
}

/// What of the install runs, found again as the run begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Running {
    Nothing,
    /// Only modules' programs: they quit, and are not opened again.
    Modules,
    /// A Hexway: it quits, and opens again after the run.
    Hexway,
}

/// What still runs from the install folder, whatever its window says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LeftRunning {
    Nothing,
    /// A program in this session, which nothing more can be asked of.
    Here,
    /// One in another session of this account, which no window tells of.
    OtherSession,
    /// Windows does not say, and a program's file is in use.
    Unknown,
}

/// How far the version just installed came once it was opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Opening {
    Started,
    /// Still starting after the longest wait, or the person closed Setup.
    StillStarting,
    /// Its process ended first.
    Ended,
}

/// Why staging the new program stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StageFailure {
    DiskFull,
    Cancelled,
    Other,
}

/// Why the swap did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SwapFailure {
    /// A program held the file through every retry.
    InUse,
    Other,
}

/// What each step asks of Windows and the disk. The hands keep what an undo
/// needs: the record and the Installed apps entry before, whether a program
/// was there, whether the link was.
pub(super) trait SetupHands {
    /// Say the step under way.
    fn report(&mut self, step: ProgressStep);
    fn cancelled(&self) -> bool;
    /// Wait while the person is asked whether to stop.
    fn wait_while_asked(&mut self);
    /// Show `failure` and wait for the person's answer.
    fn ask(&mut self, failure: RunFailure) -> Answer;
    /// A stop asked until now counts no more: the run is past it.
    fn forget_stop(&mut self);
    /// Check the folder again, make it when it is not there, and probe it.
    fn prepare_folder(&mut self) -> Result<(), FolderRefusal>;
    /// Take away the folder the run made, when it is empty.
    fn unprepare_folder(&mut self);
    /// Finish or clear what a run that died left.
    fn repair_leftovers(&mut self);
    fn has_room(&self) -> bool;
    /// Write the new program beside the old, read it back and check it.
    fn stage(&mut self) -> Result<(), StageFailure>;
    fn unstage(&mut self);
    /// What of the install runs now.
    fn finds_running(&mut self) -> Running;
    /// Ask every running program of the install to quit, or end each when
    /// `end`, and wait.
    fn quit_hexways(&mut self, end: bool) -> QuitAnswer;
    /// Wait, at most a while, for the programs already asked to quit that hold
    /// no work: the person gave up, and they end all the same.
    fn wait_for_asked(&mut self);
    /// What a running Hexway is busy with that no quit waits for, read
    /// afresh.
    fn busy(&mut self) -> Option<Busy>;
    /// What still runs from the install folder, with a moment for what ends
    /// by itself when `patient`.
    fn left_running(&mut self, patient: bool) -> LeftRunning;
    /// Put the Windows taskbar back from the record a Hexway that is gone
    /// left, if any.
    fn settle_taskbar(&mut self);
    /// Put it back once, with no wait, when the Hexway that held it is gone.
    fn settle_taskbar_once(&mut self);
    fn pin_settings(&mut self, change: VersionChange) -> Result<(), String>;
    /// Open again the Hexway that quit for the run.
    fn reopen_old(&mut self);
    /// Write the record as an install under way, the old and new files
    /// listed together, once a Hexboard the run takes away records no more.
    fn mark_installing(&mut self) -> Result<(), String>;
    fn restore_record(&mut self);
    fn swap(&mut self) -> Result<(), SwapFailure>;
    fn unswap(&mut self);
    /// Write, keep or take away the shortcuts as the job plans; never fails
    /// the run.
    fn write_shortcuts(&mut self) -> LinksWritten;
    /// Take away the shortcuts the run made where there were none.
    fn unwrite_shortcuts(&mut self);
    /// Write the record exact: the install is done.
    fn finish_record(&mut self) -> Result<(), String>;
    fn write_apps_entry(&mut self) -> Result<(), String>;
    /// Put the entry back as it was before the run wrote it.
    fn unwrite_apps_entry(&mut self);
    /// List the modules the run adds with no file, and delete what the person
    /// asked to delete unless `hexway_runs` again: what of it was not done; never
    /// fails the run.
    fn settle_modules(&mut self, hexway_runs: bool) -> ModulesUndone;
    fn set_sign_in(&mut self, sign_in: SignIn);
    fn start_new(&mut self) -> Result<(), FinishProblem>;
    /// Wait until the Hexway `start_new` opened has started, or ended.
    fn wait_for_start(&mut self) -> Opening;
    /// Remove what the run kept aside, best effort.
    fn clean_up(&mut self);
    /// Remove the emptied staging alone: a version that can be put back stays.
    fn keep_previous(&mut self);
    /// Put the old programs, record, entry and shortcuts back over the new
    /// ones, which no longer run. Returns whether they landed; one that did not
    /// can be tried again.
    fn put_old_back(&mut self) -> bool;
    /// Put the settings from before back too, when the version put back cannot
    /// read those of the new one.
    fn put_settings_back(&mut self);
    /// Say that the version just taken away is not to be offered again.
    fn skip_new_version(&mut self);
}
