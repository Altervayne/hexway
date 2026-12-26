//! What the launcher worker serves, on its own thread. A routine's launch is
//! dropped unrun when its run has ended by the time it comes up, so Stop
//! cancels what is queued; a hidden run whose exit code is wanted, and the
//! process a window button's launch started, are watched (`launch_watch`).
//! Terminal and Control Panel are decided here as they run, since the
//! registry and the file checks they need can wait.

// -- Std Imports --
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::launch_watch::{launch_watched, watch_pending};
use crate::app::request_worker::{OutcomeQueue, RequestWorker};
use crate::app::routine::Ticket;
use crate::app::terminal::{StoodIn, terminal_launch};
use crate::config::TerminalChoice;
use crate::hexboard::is_link;
use crate::jump::{JumpItem, JumpTarget};
use crate::platform::{
    JumpRun, LaunchOutcome, LaunchRequest, PathPresence, WorkerPoster, control_panel_turned_off, detect_shells, launch,
    not_found_code, probe_path, run_jump_item,
};

/// Control Panel, by its full path: a bare name is searched for.
const CONTROL_PANEL: &str = "%SystemRoot%\\System32\\control.exe";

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
    /// Launch, naming the launch in a failure report by `label`; `pending`
    /// names the window button that waits for it, and that launch's serial.
    Launch {
        label: String,
        request: LaunchRequest,
        step: Option<StepLaunch>,
        pending: Option<(u64, u64)>,
    },
    /// Check whether each path is there.
    Probe(Vec<String>),
    /// A Hexway action decided here, at the moment it runs.
    Builtin { label: String, launch: BuiltinLaunch },
    /// A jump list item, by its default verb.
    JumpItem(JumpItem),
}

/// What the worker decides as it runs: Terminal from the shells this PC has
/// now, and Control Panel unless a policy turns it off.
pub(in crate::app) enum BuiltinLaunch {
    Terminal {
        choice: TerminalChoice,
        elevated: bool,
        /// Windows Terminal's app, when the apps list holds it.
        terminal_app: Option<String>,
    },
    ControlPanel,
}

/// How a Hexway action decided here went.
pub(in crate::app) enum BuiltinResult {
    /// Launched, standing in for the choice when it cannot open.
    Launched {
        outcome: LaunchOutcome,
        stands_in_for: Option<StoodIn>,
    },
    /// A policy turns it off: nothing ran.
    TurnedOff,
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
    /// The launch a window button waits for failed: its key and serial.
    LaunchFailed((u64, u64)),
    /// The process that launch started ended.
    ProcessEnded((u64, u64)),
    /// A step of a run that had ended was dropped unrun.
    Dropped,
    Probed(Vec<(String, PathPresence)>),
    Builtin {
        label: String,
        result: BuiltinResult,
    },
    /// How a jump list item, by what it runs, ran.
    JumpItem { target: JumpTarget, run: JumpRun },
}

/// The launcher worker and the queue it answers through.
pub(in crate::app) struct Launcher {
    pub(in crate::app) worker: RequestWorker<LauncherRequest>,
    pub(in crate::app) outcomes: OutcomeQueue<LauncherOutcome>,
    /// The requests handed over and not yet served.
    pub(in crate::app) waiting: Arc<AtomicUsize>,
    /// When the requests waiting began to wait: the first handed over
    /// while none was.
    pub(in crate::app) waiting_since: Mutex<Option<Instant>>,
}

impl Launcher {
    /// Hand the worker `request`, counted until it is served. Returns false
    /// when the worker has stopped.
    pub(in crate::app) fn request(&self, request: LauncherRequest) -> bool {
        if self.waiting.fetch_add(1, Ordering::SeqCst) == 0 {
            *self.waiting_since.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
        }
        let sent = self.worker.request(request);
        if !sent {
            self.waiting.fetch_sub(1, Ordering::SeqCst);
        }
        sent
    }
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
            pending,
        } => {
            if let Some(step) = step {
                if step.ticket.is_some_and(|ticket| !live.holds(ticket)) {
                    return LauncherOutcome::Dropped;
                }
                if step.watch_exit {
                    return launch_watched(label, &request, step, outcomes, poster);
                }
            }
            let outcome = launch_there(&request);
            if let Some(launch) = pending {
                watch_pending(launch, outcome, outcomes, poster);
            }
            LauncherOutcome::Launched {
                outcome,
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
        LauncherRequest::Builtin { label, launch: action } => LauncherOutcome::Builtin {
            label,
            result: run_builtin(action),
        },
        LauncherRequest::JumpItem(item) => LauncherOutcome::JumpItem { run: run_jump_item(&item.target), target: item.target },
    }
}

/// Launch `request`, unless its file is gone.
fn launch_there(request: &LaunchRequest) -> LaunchOutcome {
    gone_code(request).map_or_else(|| launch(request), |code| LaunchOutcome::Failed { code })
}

/// The error of a path meant as it is that is not there: Windows may start
/// `name.exe` in place of a `name` that is gone. A link is looked for nowhere.
pub(super) fn gone_code(request: &LaunchRequest) -> Option<u32> {
    let is_path = request.literal && !is_link(&request.target);
    is_path.then(|| not_found_code(&request.target)).flatten()
}

/// Decide and run a Hexway action: the shells are looked for again, so one
/// installed or removed since the last look is seen.
fn run_builtin(action: BuiltinLaunch) -> BuiltinResult {
    match action {
        BuiltinLaunch::Terminal {
            choice,
            elevated,
            terminal_app,
        } => {
            let planned = terminal_launch(&choice, &detect_shells(), terminal_app.as_deref(), elevated);
            BuiltinResult::Launched {
                outcome: launch(&planned.request),
                stands_in_for: planned.stands_in_for,
            }
        }
        BuiltinLaunch::ControlPanel if control_panel_turned_off() => BuiltinResult::TurnedOff,
        BuiltinLaunch::ControlPanel => BuiltinResult::Launched {
            outcome: launch(&LaunchRequest::open(CONTROL_PANEL)),
            stands_in_for: None,
        },
    }
}
