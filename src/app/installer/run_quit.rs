//! The run asking the programs of the install to quit, until they do or the
//! person gives up, and looking for one that runs in another session of this
//! account, which no window here tells of.

// -- Crate Imports --
use super::hands::{Answer, LeftRunning, QuitAnswer, Running, SetupHands};
use super::job::RunEnd;
use crate::ui::{ProgressStep, RunFailure};

/// Ask the running Hexways to quit until they do, or the person chooses to
/// end them or gives up; the Close step is said when the progress line names
/// it. One that holds work not saved runs on until the person saved it; one
/// that also answers nothing is said as that from the second time on. The
/// taskbar's record is settled once they are gone, whether they quit or were
/// ended: a guardian asked to quit leaves it to Setup. Giving up opens again a
/// Hexway that did quit, when `hexway` ran. An `update` ends instead when
/// Hexway is busy with anything else: nobody chose to stop that. Returns
/// whether they were ended.
pub(super) fn quit(hands: &mut impl SetupHands, named: bool, hexway: bool, update: bool) -> Result<bool, RunEnd> {
    if named {
        hands.report(ProgressStep::Close);
    }
    let (mut ending, mut hung) = (false, false);
    loop {
        if update && let Some(busy) = hands.busy() {
            return Err(give_up(hands, hexway, RunEnd::Failed(RunFailure::Busy(busy))));
        }
        let answer = hands.quit_hexways(ending);
        let failure = match answer {
            QuitAnswer::Ended => break,
            QuitAnswer::Cancelled => return Err(give_up(hands, hexway, RunEnd::Cancelled)),
            QuitAnswer::StillRunning => RunFailure::NotQuitting,
            QuitAnswer::Hung(busy) if hung => RunFailure::NotAnswering(busy),
            QuitAnswer::Busy(busy) | QuitAnswer::Hung(busy) => RunFailure::Unsaved(busy),
        };
        hung = matches!(answer, QuitAnswer::Hung(_));
        match hands.ask(failure) {
            Answer::TryAgain => ending = false,
            Answer::End => ending = true,
            Answer::Stop | Answer::PutBack => return Err(give_up(hands, hexway, RunEnd::Stopped)),
        }
    }
    hands.settle_taskbar();
    Ok(ending)
}

/// End the run as `end` with every program of the install as it was: one
/// already asked to quit still does, so it is waited for, and a Hexway that is
/// gone then opens again when `hexway` ran.
fn give_up(hands: &mut impl SetupHands, hexway: bool, end: RunEnd) -> RunEnd {
    hands.wait_for_asked();
    hands.settle_taskbar_once();
    if hexway && hands.finds_running() != Running::Hexway {
        hands.reopen_old();
    }
    end
}

/// Wait until nothing of the install runs in another session, nor may run
/// where Windows does not say, or the person gives up.
pub(super) fn alone(hands: &mut impl SetupHands) -> Result<(), RunEnd> {
    loop {
        let failure = match hands.left_running(false) {
            LeftRunning::OtherSession => RunFailure::OtherSession,
            // A program here is asked to quit next, and looked for again
            // before anything changes.
            LeftRunning::Unknown if hands.finds_running() == Running::Nothing => RunFailure::MaybeRunning,
            _ => return Ok(()),
        };
        if hands.ask(failure) != Answer::TryAgain {
            return Err(RunEnd::Stopped);
        }
    }
}
