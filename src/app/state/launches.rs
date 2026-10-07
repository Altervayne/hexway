//! Launching off the UI thread. Every launch goes to the launcher worker, so
//! the UI thread never waits on the shell and the clock never stops for a slow
//! target. The worker also probes the paths path tiles open, since a file
//! query can block too. Results come back through its outcome queue, drained
//! on every signal and on every Start open.

// -- Std Imports --
use std::sync::atomic::AtomicBool;

// -- Crate Imports --
use super::AppState;
use crate::app::request_worker::{
    OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes,
};
use crate::error::Error;
use crate::platform::{
    LaunchOutcome, LaunchRequest, PathPresence, SystemEvent, launch, probe_path,
};

// ############
// # Messages #
// ############

/// What the launcher worker is asked.
pub(in crate::app) enum LauncherRequest {
    /// Launch, naming the launch in a failure report by `label`.
    Launch {
        label: String,
        request: LaunchRequest,
    },
    /// Check whether each path is there.
    Probe(Vec<String>),
}

/// What the launcher worker answers.
pub(in crate::app) enum LauncherOutcome {
    Launched {
        label: String,
        outcome: LaunchOutcome,
    },
    Probed(Vec<(String, PathPresence)>),
}

/// The launcher worker and the queue it answers through.
pub(in crate::app) struct Launcher {
    pub(in crate::app) worker: RequestWorker<LauncherRequest>,
    pub(in crate::app) outcomes: OutcomeQueue<LauncherOutcome>,
}

fn serve(request: LauncherRequest, _stop: &AtomicBool) -> LauncherOutcome {
    match request {
        LauncherRequest::Launch { label, request } => LauncherOutcome::Launched {
            outcome: launch(&request),
            label,
        },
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

// ############
// # Launches #
// ############

impl AppState {
    /// Start the launcher worker.
    pub(super) fn spawn_launcher(&mut self) -> Result<(), Error> {
        let outcomes = outcome_queue();
        let poster = self.host.handle().worker_poster();
        let worker = RequestWorker::spawn(
            "launcher",
            ServeOrder::InOrder,
            std::sync::Arc::clone(&outcomes),
            move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: a launch report could not be posted: {error}");
                }
            },
            serve,
        )
        .map_err(crate::app::Error::from)?;
        self.workers.launcher = Some(Launcher { worker, outcomes });
        Ok(())
    }

    /// Hand a launch to the worker. `label` names it in a failure report.
    pub(super) fn request_launch(&self, label: &str, request: LaunchRequest) {
        self.send_to_launcher(LauncherRequest::Launch {
            label: label.to_owned(),
            request,
        });
    }

    /// Ask the worker whether each path is there.
    pub(super) fn request_probe(&self, paths: Vec<String>) {
        if !paths.is_empty() {
            self.send_to_launcher(LauncherRequest::Probe(paths));
        }
    }

    fn send_to_launcher(&self, request: LauncherRequest) {
        let sent = self
            .workers
            .launcher
            .as_ref()
            .is_some_and(|launcher| launcher.worker.request(request));
        if !sent {
            eprintln!("hexway: the launcher is not running; nothing was opened");
        }
    }

    /// Take every launcher outcome: report failed launches, and hand probe
    /// results to Start.
    pub(super) fn drain_launcher_outcomes(&mut self) {
        let Some(launcher) = &self.workers.launcher else {
            return;
        };
        for outcome in take_outcomes(&launcher.outcomes) {
            match outcome {
                LauncherOutcome::Launched {
                    outcome: LaunchOutcome::Launched,
                    ..
                } => {}
                LauncherOutcome::Launched {
                    label,
                    outcome: LaunchOutcome::Failed { code },
                } => eprintln!("hexway: {label} could not be opened (win32 error 0x{code:08X})"),
                LauncherOutcome::Probed(results) => self.apply_path_probes(results),
            }
        }
    }
}
