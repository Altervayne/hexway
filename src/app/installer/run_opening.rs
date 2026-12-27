//! The end of an update: the new Hexway is opened, and the old one stays kept
//! until the new one proved itself. A version that ends before that is said, and
//! the old one goes back only on the person's click; one still starting after
//! the longest wait is left to it, and takes the kept programs away itself
//! once it runs. Closing Setup before then keeps the old one too: the next Setup
//! offers it, and puts it back the same way.

// -- Crate Imports --
use super::hands::{Answer, LeftRunning, Opening, Running, SetupHands};
use super::job::RunEnd;
use super::run_quit::{alone, quit};
use crate::ui::{FinishCase, FinishProblem, ProgressStep, RunFailure};

/// Open the Hexway an update installed and end the run as `case` says, or on
/// what the person chose for a version that does not start.
pub(super) fn open_updated(hands: &mut impl SetupHands, case: FinishCase) -> RunEnd {
    loop {
        let opening = match hands.start_new() {
            Ok(()) => hands.wait_for_start(),
            Err(FinishProblem::NotOpened(_)) => Opening::Ended,
            // Only Setup may not start it: the person does, and it was never
            // seen to start.
            Err(problem) => {
                hands.keep_previous();
                return RunEnd::Finished(FinishCase { problem: Some(problem), ..case });
            }
        };
        match opening {
            Opening::Started => hands.clean_up(),
            Opening::StillStarting => hands.keep_previous(),
            Opening::Ended => match ask_the_way_back(hands) {
                Some(end) => return end,
                None => continue,
            },
        }
        return RunEnd::Finished(FinishCase { reopened: true, ..case });
    }
}

/// What trying to put the version from before back came to.
enum PutBack {
    Done(RunEnd),
    /// It did not land; the next try takes it up whole.
    Failed,
    /// The person gave up on closing what still runs.
    StillRuns(RunEnd),
}

/// Ask what becomes of a version that does not start: how the run ends, or
/// `None` to open it once more.
fn ask_the_way_back(hands: &mut impl SetupHands) -> Option<RunEnd> {
    let mut failure = RunFailure::DoesNotStart;
    loop {
        match hands.ask(failure) {
            Answer::TryAgain if failure == RunFailure::DoesNotStart => return None,
            Answer::TryAgain | Answer::PutBack => match put_back(hands, false) {
                PutBack::Done(end) => return Some(end),
                PutBack::Failed => failure = RunFailure::NotPutBack,
                PutBack::StillRuns(_) => {}
            },
            Answer::End | Answer::Stop => {
                hands.keep_previous();
                return Some(RunEnd::Stopped);
            }
        }
    }
}

/// Put the version an earlier run kept back over the installed one.
pub(super) fn run_way_back(hands: &mut impl SetupHands) -> RunEnd {
    hands.report(ProgressStep::Check);
    let hexway = hands.finds_running() == Running::Hexway;
    loop {
        match put_back(hands, hexway) {
            PutBack::Done(end) | PutBack::StillRuns(end) => return end,
            PutBack::Failed if hands.ask(RunFailure::NotPutBack) == Answer::TryAgain => {}
            PutBack::Failed => {
                hands.keep_previous();
                return RunEnd::Stopped;
            }
        }
    }
}

/// Put the version from before back and open it, once nothing of the install
/// runs; giving up opens a Hexway that quit again, when `hexway` ran.
fn put_back(hands: &mut impl SetupHands, hexway: bool) -> PutBack {
    // What the new version left running, its guardian among them, and the
    // taskbar it may have taken.
    if let Err(end) = alone(hands).and_then(|()| quit(hands, false, hexway, false).map(|_| ())) {
        return PutBack::StillRuns(end);
    }
    if hands.left_running(true) != LeftRunning::Nothing || !hands.put_old_back() {
        return PutBack::Failed;
    }
    hands.put_settings_back();
    hands.clean_up();
    // Before it opens: it would offer the version it just replaced.
    hands.skip_new_version();
    PutBack::Done(RunEnd::WentBack { opened: hands.start_new().is_ok() })
}
