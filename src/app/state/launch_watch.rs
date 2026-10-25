//! Watching what the launcher worker started, from short-lived threads that
//! are never joined and end on their own within their wait: a hidden run whose
//! exit code a routine or a command wants, and the process a window button's
//! launch started, whose end starts the button's last grace; a launch that
//! failed ends its button's wait at once.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::launch_serve::{LauncherOutcome, StepLaunch};
use crate::app::request_worker::OutcomeQueue;
use crate::app::windows::launch_pending::PENDING_WAIT;
use crate::platform::{
    HiddenExit, LaunchOutcome, LaunchRequest, SystemEvent, WorkerPoster, launch_hidden_watched,
    wait_for_process_end,
};

/// Report the launch `launch` (its button's key and its serial) failed, or,
/// from a short-lived thread, that the process it started ended within the
/// wait. A launch the shell handed to a running process waits for a window
/// instead.
pub(super) fn watch_pending(
    launch: (u64, u64),
    outcome: LaunchOutcome,
    outcomes: &OutcomeQueue<LauncherOutcome>,
    poster: WorkerPoster,
) {
    let process_id = match outcome {
        LaunchOutcome::Failed { .. } => {
            report(LauncherOutcome::LaunchFailed(launch), outcomes, poster);
            return;
        }
        LaunchOutcome::Launched { process_id: None } => return,
        LaunchOutcome::Launched {
            process_id: Some(process_id),
        } => process_id,
    };
    let outcomes = Arc::clone(outcomes);
    let watcher = std::thread::Builder::new()
        .name("launch-watch".to_owned())
        .spawn(move || {
            if wait_for_process_end(process_id, PENDING_WAIT) {
                report(LauncherOutcome::ProcessEnded(launch), &outcomes, poster);
            }
        });
    if watcher.is_err() {
        eprintln!("hexway: a launch's end cannot be watched; its button waits for its window");
    }
}

fn report(outcome: LauncherOutcome, outcomes: &OutcomeQueue<LauncherOutcome>, poster: WorkerPoster) {
    outcomes
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(outcome);
    let _ = poster.post_signal(SystemEvent::WorkResultsReady);
}

/// Start a hidden run and hand its process to a thread that waits for its
/// exit up to the step's timeout, reports it, and ends. The thread is never
/// joined: it ends on its own within the timeout, or with the process.
pub(super) fn launch_watched(
    label: String,
    request: &LaunchRequest,
    step: StepLaunch,
    outcomes: &OutcomeQueue<LauncherOutcome>,
    poster: WorkerPoster,
) -> LauncherOutcome {
    let mut process = match launch_hidden_watched(request) {
        Ok(process) => process,
        Err(code) => {
            return LauncherOutcome::Launched {
                label,
                outcome: LaunchOutcome::Failed { code },
                step: Some(step),
            };
        }
    };
    let outcomes = Arc::clone(outcomes);
    let waiter_label = label.clone();
    let waiter = std::thread::Builder::new()
        .name("hidden-run".to_owned())
        .spawn(move || {
            let code = match process.wait(step.timeout) {
                HiddenExit::Exited(code) => Some(code),
                HiddenExit::StillRunning => None,
            };
            outcomes
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(LauncherOutcome::Exited {
                    label: waiter_label,
                    ticket: step.ticket,
                    code,
                });
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
    if waiter.is_err() {
        eprintln!("hexway: {label} started, but its exit code cannot be watched");
    }
    LauncherOutcome::Launched {
        label,
        outcome: LaunchOutcome::Launched { process_id: None },
        step: Some(StepLaunch {
            watch_exit: waiter.is_ok(),
            ..step
        }),
    }
}
