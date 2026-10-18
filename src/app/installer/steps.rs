//! The install's order, apart from Windows and the disk, over hands a test
//! can fake. The new program is staged while Hexway still runs; only then is
//! Hexway asked to quit, and a Hexway that will not quit leaves everything as
//! it was until the person chooses. The settings are pinned before a version
//! change, and a pin that fails stops the install. The swap is the commit
//! point: before it, a stop puts everything back and opens the old Hexway
//! again; after it, nothing stops the run, and a failure puts the old program
//! and the Installed apps entry back. The Start menu entry, the record and the
//! entry follow, the entry last, then Start with Windows and the new Hexway
//! when one ran. A stop asked during the copy is answered before any Hexway
//! quits, and a Hexway started since the first page quits too.

// -- Crate Imports --
use super::sign_in::SignIn;
use crate::config::VersionChange;
use crate::ui::{FinishCase, FinishProblem, InstallerFlow, ProgressStep, RunFailure};

/// One run of Setup, as the first page and the facts decide it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct InstallJob {
    pub(super) flow: InstallerFlow,
    /// A Hexway runs now: it quits for the swap and opens again after.
    pub(super) running: bool,
    pub(super) version_change: Option<VersionChange>,
    pub(super) sign_in: SignIn,
    /// A fresh install found settings from before.
    pub(super) settings_found: bool,
}

impl InstallJob {
    /// The steps the progress line names, in order.
    pub(super) fn steps(&self) -> Vec<ProgressStep> {
        if self.running {
            vec![ProgressStep::Check, ProgressStep::Copy, ProgressStep::Close, ProgressStep::StartMenu, ProgressStep::Reopen]
        } else {
            vec![ProgressStep::Check, ProgressStep::Copy, ProgressStep::StartMenu]
        }
    }
}

/// What the person answered a failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    TryAgain,
    /// End the Hexway that will not quit.
    End,
    /// Give up: everything stays as it was.
    Stop,
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum RunEnd {
    Finished(FinishCase),
    /// The person stopped it; everything was put back.
    Cancelled,
    /// The person gave up after a failure; everything was put back.
    Stopped,
    /// A failure Try again cannot help; everything was put back.
    Failed(RunFailure),
}

/// What asking the running Hexways to quit came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum QuitAnswer {
    Ended,
    StillRunning,
    /// The person stopped the run before any of them quit.
    Cancelled,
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
    /// Finish or clear what a run that died left.
    fn repair_leftovers(&mut self);
    fn has_room(&self) -> bool;
    /// Write the new program beside the old, read it back and check it.
    fn stage(&mut self) -> Result<(), StageFailure>;
    fn unstage(&mut self);
    /// Whether a Hexway runs now.
    fn finds_running(&mut self) -> bool;
    /// Ask every running Hexway to quit, or end each when `end`, and wait.
    fn quit_hexways(&mut self, end: bool) -> QuitAnswer;
    /// Put the Windows taskbar back from the record an ended Hexway left.
    fn settle_taskbar(&mut self);
    fn pin_settings(&mut self, change: VersionChange) -> Result<(), String>;
    /// Open again the Hexway that quit for the run.
    fn reopen_old(&mut self);
    /// Write the record as an install under way, the old and new files
    /// listed together.
    fn mark_installing(&mut self) -> Result<(), String>;
    fn restore_record(&mut self);
    fn swap(&mut self) -> Result<(), SwapFailure>;
    fn unswap(&mut self);
    fn write_shortcut(&mut self) -> Result<(), String>;
    fn unwrite_shortcut(&mut self);
    /// Write the record exact: the install is done.
    fn finish_record(&mut self) -> Result<(), String>;
    fn write_apps_entry(&mut self) -> Result<(), String>;
    /// Put the entry back as it was before the run wrote it.
    fn unwrite_apps_entry(&mut self);
    fn set_sign_in(&mut self, sign_in: SignIn);
    fn start_new(&mut self) -> Result<(), FinishProblem>;
    /// Remove what the run kept aside, best effort.
    fn clean_up(&mut self);
}

/// One go at the run: its end, or another go after a failure the person
/// answered with Try again.
enum Attempt {
    Done(RunEnd),
    Again,
}

/// Run `job` through `hands`.
pub(super) fn run_install(hands: &mut impl SetupHands, job: &InstallJob) -> RunEnd {
    loop {
        if let Attempt::Done(end) = attempt(hands, job) {
            return end;
        }
    }
}

fn attempt(hands: &mut impl SetupHands, job: &InstallJob) -> Attempt {
    hands.report(ProgressStep::Check);
    hands.repair_leftovers();
    if !hands.has_room() {
        return Attempt::Done(RunEnd::Failed(RunFailure::DiskFull));
    }
    hands.report(ProgressStep::Copy);
    // A stop asked while the copy ran is answered before any Hexway quits.
    let staged = hands.stage().and_then(|()| {
        hands.wait_while_asked();
        if hands.cancelled() { Err(StageFailure::Cancelled) } else { Ok(()) }
    });
    if let Err(failure) = staged {
        hands.unstage();
        return Attempt::Done(match failure {
            StageFailure::Cancelled => RunEnd::Cancelled,
            StageFailure::DiskFull => RunEnd::Failed(RunFailure::DiskFull),
            StageFailure::Other => RunEnd::Failed(RunFailure::Other),
        });
    }
    // A Hexway started since the first page quits and opens again too.
    let running = job.running || hands.finds_running();
    let ended = match running {
        true => match quit(hands, job.running) {
            Ok(ended) => ended,
            Err(end) => {
                hands.unstage();
                return Attempt::Done(end);
            }
        },
        false => false,
    };
    // From here a failure opens the old Hexway again.
    if let Some(change) = job.version_change {
        if hands.pin_settings(change).is_err() {
            undo_before_swap(hands, running, false);
            return answered(hands.ask(RunFailure::SavePoint));
        }
    }
    hands.wait_while_asked();
    if hands.cancelled() {
        undo_before_swap(hands, running, false);
        return Attempt::Done(RunEnd::Cancelled);
    }
    hands.report(ProgressStep::StartMenu);
    if hands.mark_installing().is_err() {
        undo_before_swap(hands, running, false);
        return Attempt::Done(RunEnd::Failed(RunFailure::Other));
    }
    if let Err(failure) = hands.swap() {
        undo_before_swap(hands, running, true);
        return match failure {
            SwapFailure::InUse => answered(hands.ask(RunFailure::InUse)),
            SwapFailure::Other => Attempt::Done(RunEnd::Failed(RunFailure::Other)),
        };
    }
    // Past the commit point: a failure puts the old program and the old
    // Installed apps entry back.
    let written = hands
        .write_shortcut()
        .and_then(|()| hands.finish_record())
        .and_then(|()| hands.write_apps_entry());
    if written.is_err() {
        hands.unwrite_apps_entry();
        hands.unwrite_shortcut();
        hands.unswap();
        undo_before_swap(hands, running, true);
        return Attempt::Done(RunEnd::Failed(RunFailure::Other));
    }
    hands.set_sign_in(job.sign_in);
    let mut case = FinishCase { ended, settings_found: job.settings_found, ..FinishCase::default() };
    if running {
        if job.running {
            hands.report(ProgressStep::Reopen);
        }
        match hands.start_new() {
            Ok(()) => case.reopened = true,
            Err(problem) => case.problem = Some(problem),
        }
    }
    hands.clean_up();
    Attempt::Done(RunEnd::Finished(case))
}

/// Ask the running Hexways to quit until they do, or the person chooses to
/// end them or gives up; the Close step is said when the progress line names
/// it. Returns whether they were ended.
fn quit(hands: &mut impl SetupHands, named: bool) -> Result<bool, RunEnd> {
    if named {
        hands.report(ProgressStep::Close);
    }
    let mut ending = false;
    loop {
        match hands.quit_hexways(ending) {
            QuitAnswer::Ended => break,
            QuitAnswer::Cancelled => return Err(RunEnd::Cancelled),
            QuitAnswer::StillRunning => match hands.ask(RunFailure::NotQuitting) {
                Answer::TryAgain => ending = false,
                Answer::End => ending = true,
                Answer::Stop => return Err(RunEnd::Stopped),
            },
        }
    }
    if ending {
        hands.settle_taskbar();
    }
    Ok(ending)
}

/// Put everything back as it was before the swap: the record when it was
/// written, the staged program, and the Hexway that quit.
fn undo_before_swap(hands: &mut impl SetupHands, running: bool, record_written: bool) {
    if record_written {
        hands.restore_record();
    }
    hands.unstage();
    if running {
        hands.reopen_old();
    }
}

/// The person's answer to a failure that put everything back.
fn answered(answer: Answer) -> Attempt {
    match answer {
        Answer::TryAgain => Attempt::Again,
        Answer::End | Answer::Stop => Attempt::Done(RunEnd::Stopped),
    }
}
