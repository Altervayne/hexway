//! The install's order, apart from Windows and the disk, over hands a test
//! can fake. The folder is checked again, made and probed before anything
//! is written in it; a folder that fails goes back to the first page with
//! its reason. The new program is staged while Hexway still runs; only then
//! is Hexway asked to quit, and a Hexway that will not quit leaves
//! everything as it was until the person chooses. The settings are pinned
//! before a version change, and a pin that fails stops the install. The swap
//! is the commit point: before it, a stop puts everything back and opens
//! the old Hexway again; after it, nothing stops the run, and a failure puts
//! the old program and the Installed apps entry back. The shortcuts, the
//! record and the entry follow, the entry last, then Start with Windows and
//! the new Hexway when one ran; a shortcut that cannot be written never
//! undoes the install, and the end says which one is missing. A stop asked
//! during the copy is answered before any Hexway quits, and a Hexway started
//! since the first page quits too. A program still running from the folder as
//! the swap comes, in another session say, stops it there: renaming over a
//! running program succeeds, so the swap itself would never tell. A run that
//! does not finish takes away the folder it made.

// -- Crate Imports --
pub(super) use super::hands::{Answer, LeftRunning, Opening, QuitAnswer, Running, SetupHands, StageFailure, SwapFailure};
pub(super) use super::job::{InstallJob, LinksWritten, RunEnd};
use super::run_opening::open_updated;
use super::run_quit::{alone, quit};
use crate::ui::{FinishCase, ProgressStep, RunFailure};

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
            if !matches!(end, RunEnd::Finished(_)) {
                hands.unprepare_folder();
            }
            return end;
        }
    }
}

fn attempt(hands: &mut impl SetupHands, job: &InstallJob) -> Attempt {
    hands.report(ProgressStep::Check);
    if let Err(refusal) = hands.prepare_folder() {
        return Attempt::Done(RunEnd::Refused(refusal));
    }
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
    // A Hexway started since the first page quits and opens again too; a
    // module's program open now only quits.
    let found = hands.finds_running();
    let running = job.running || found == Running::Hexway;
    // Told before anything quits; whatever starts later is met at the swap.
    if let Err(end) = alone(hands) {
        hands.unstage();
        return Attempt::Done(end);
    }
    let ended = match running || found == Running::Modules {
        true => match quit(hands, job.running, running, job.update) {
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
    if stopped(hands) {
        undo_before_swap(hands, running, false);
        return Attempt::Done(RunEnd::Cancelled);
    }
    let left = match hands.left_running(true) {
        LeftRunning::Nothing => None,
        LeftRunning::Here => Some(RunFailure::InUse),
        LeftRunning::OtherSession => Some(RunFailure::OtherSession),
        LeftRunning::Unknown => Some(RunFailure::MaybeRunning),
    };
    if let Some(failure) = left {
        undo_before_swap(hands, running, false);
        return answered(hands.ask(failure));
    }
    // That look takes a moment: a stop asked during it still counts.
    if stopped(hands) {
        undo_before_swap(hands, running, false);
        return Attempt::Done(RunEnd::Cancelled);
    }
    hands.report(job.commit);
    // A stop too late for this run is no answer to anything asked after it.
    hands.forget_stop();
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
    // Installed apps entry back. A shortcut is no part of that: one that
    // cannot be written is said at the end, the install stands.
    let links = hands.write_shortcuts();
    let written = hands.finish_record().and_then(|()| hands.write_apps_entry());
    if written.is_err() {
        hands.unwrite_apps_entry();
        hands.unwrite_shortcuts();
        hands.unswap();
        undo_before_swap(hands, running, true);
        return Attempt::Done(RunEnd::Failed(RunFailure::Other));
    }
    // The install stands: nothing below is put back, so what cannot be undone
    // happens only here, before Hexway opens.
    let hexway_runs = hands.finds_running() == Running::Hexway;
    let modules = hands.settle_modules(hexway_runs);
    hands.set_sign_in(job.sign_in);
    let mut case = FinishCase {
        ended,
        settings_found: job.settings_found,
        missing: links.missing,
        no_start_entry: !links.start_entry,
        modules,
        ..FinishCase::default()
    };
    if running {
        if job.running {
            hands.report(ProgressStep::Reopen);
        }
        if job.update {
            return Attempt::Done(open_updated(hands, case));
        }
        match hands.start_new() {
            Ok(()) => case.reopened = true,
            Err(problem) => case.problem = Some(problem),
        }
    }
    // Nobody saw this version run yet: the one before stays until it has.
    hands.keep_previous();
    Attempt::Done(RunEnd::Finished(case))
}

/// Whether the person stopped the run, once a question about it is answered.
fn stopped(hands: &mut impl SetupHands) -> bool {
    hands.wait_while_asked();
    hands.cancelled()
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
        Answer::End | Answer::PutBack | Answer::Stop => Attempt::Done(RunEnd::Stopped),
    }
}
