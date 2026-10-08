//! What the launcher worker serves, on its own thread. A routine's launch is
//! dropped unrun when its run has ended by the time it comes up, so Stop
//! cancels what is queued; a hidden run whose exit code is wanted is watched
//! by a short-lived thread that reports the code, or that it still runs when
//! the step's time is up.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

// -- Crate Imports --
use crate::app::request_worker::{OutcomeQueue, RequestWorker};
use crate::app::routine::Ticket;
use crate::platform::{
    HiddenExit, LaunchOutcome, LaunchRequest, PathPresence, SystemEvent, WorkerPoster, launch,
    launch_hidden_watched, probe_path,
};

// ############
// # Messages #
// ############

/// A watched launch: a routine step's (with its ticket) or a quick command's
/// on its own (no ticket), whether its exit code is watched, and how long it
/// may take.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct StepLaunch {
    pub(in crate::app) ticket: Option<Ticket>,
    pub(in crate::app) watch_exit: bool,
    pub(in crate::app) timeout: Duration,
}

/// The attempt the runner waits on, shared with the worker: a step launch
/// for any other run or attempt is dropped unrun. Zero is none; runs count
/// from one.
#[derive(Debug, Default)]
pub(in crate::app) struct LiveTicket {
    run: AtomicU64,
    attempt: AtomicU64,
}

impl LiveTicket {
    pub(in crate::app) fn set(&self, ticket: Option<Ticket>) {
        let (run, attempt) = ticket.map_or((0, 0), |ticket| (ticket.run, ticket.attempt));
        self.run.store(run, Ordering::SeqCst);
        self.attempt.store(attempt, Ordering::SeqCst);
    }

    fn holds(&self, ticket: Ticket) -> bool {
        self.run.load(Ordering::SeqCst) == ticket.run
            && self.attempt.load(Ordering::SeqCst) == ticket.attempt
    }
}

/// What the launcher worker is asked.
pub(in crate::app) enum LauncherRequest {
    /// Launch, naming the launch in a failure report by `label`.
    Launch {
        label: String,
        request: LaunchRequest,
        step: Option<StepLaunch>,
    },
    /// Check whether each path is there.
    Probe(Vec<String>),
}

/// What the launcher worker answers.
pub(in crate::app) enum LauncherOutcome {
    Launched {
        label: String,
        outcome: LaunchOutcome,
        step: Option<StepLaunch>,
    },
    /// A watched hidden run ended with a code, or still ran at its timeout.
    Exited {
        label: String,
        ticket: Option<Ticket>,
        code: Option<i32>,
    },
    /// A step of a run that had ended was dropped unrun.
    Dropped,
    Probed(Vec<(String, PathPresence)>),
}

/// The launcher worker and the queue it answers through.
pub(in crate::app) struct Launcher {
    pub(in crate::app) worker: RequestWorker<LauncherRequest>,
    pub(in crate::app) outcomes: OutcomeQueue<LauncherOutcome>,
}

/// Serve one request. A step of a run that has ended, or an earlier attempt
/// of a step, is dropped unrun.
pub(super) fn serve(
    request: LauncherRequest,
    live: &LiveTicket,
    outcomes: &OutcomeQueue<LauncherOutcome>,
    poster: WorkerPoster,
) -> LauncherOutcome {
    match request {
        LauncherRequest::Launch {
            label,
            request,
            step,
        } => {
            if let Some(step) = step {
                if step.ticket.is_some_and(|ticket| !live.holds(ticket)) {
                    return LauncherOutcome::Dropped;
                }
                if step.watch_exit {
                    return launch_watched(label, &request, step, outcomes, poster);
                }
            }
            LauncherOutcome::Launched {
                outcome: launch(&request),
                label,
                step,
            }
        }
        LauncherRequest::Probe(paths) => LauncherOutcome::Probed(
            paths
                .into_iter()
                .map(|path| {
                    let presence = probe_path(&path);
                    (path, presence)
                })
                .collect(),
        ),
    }
}

/// Start a hidden run and hand its process to a thread that waits for its
/// exit up to the step's timeout, reports it, and ends. The thread is never
/// joined: it ends on its own within the timeout, or with the process.
fn launch_watched(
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
