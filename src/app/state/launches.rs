//! Launching off the UI thread. Every launch goes to the launcher worker
//! (`launch_serve`), so the UI thread never waits on the shell and the clock
//! never stops for a slow target; a routine's launch carries its ticket, and
//! its outcome goes back to the runner. The worker also probes the paths path
//! tiles open, since a file query can block too. Results come back through
//! its outcome queue, drained on every signal and on every Start open.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

// -- Crate Imports --
use super::AppState;
use super::launch_serve::{Launcher, LauncherOutcome, LauncherRequest, StepLaunch, serve};
use super::run_words::{ended_with_code, launch_failed};
use crate::app::request_worker::{RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::routine::LaunchReport;
use crate::app::standalone::Awaited;
use crate::error::Error;
use crate::platform::{JumpRun, LaunchOutcome, LaunchRequest, SystemEvent};

/// The code a cancelled administrator prompt fails with.
const CANCELLED: u32 = 1223;

// ############
// # Launches #
// ############

impl AppState {
    /// Start the launcher worker.
    pub(super) fn spawn_launcher(&mut self) -> Result<(), Error> {
        let outcomes = outcome_queue();
        let poster = self.host.handle().worker_poster();
        let live = Arc::clone(&self.runs.live);
        let queue = Arc::clone(&outcomes);
        let waiting = Arc::new(AtomicUsize::new(0));
        let served = Arc::clone(&waiting);
        let worker = RequestWorker::spawn(
            "launcher",
            ServeOrder::InOrder,
            Arc::clone(&outcomes),
            move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: a launch report could not be posted: {error}");
                }
            },
            move |request, _stop: &AtomicBool| {
                let outcome = serve(request, &live, &queue, poster);
                // Every request is counted as `Launcher::request` hands it over.
                served.fetch_sub(1, Ordering::SeqCst);
                outcome
            },
        )
        .map_err(crate::app::Error::from)?;
        self.workers.launcher = Some(Launcher { worker, outcomes, waiting, waiting_since: Mutex::default() });
        Ok(())
    }

    /// Hand a launch to the worker. `label` names it in a failure report.
    pub(super) fn request_launch(&mut self, label: &str, request: LaunchRequest) {
        self.request_slot_launch(label, request, None);
    }

    /// Hand a launch to the worker for the window button and launch serial
    /// `pending`, whose wait follows what the launch does.
    pub(super) fn request_slot_launch(&mut self, label: &str, request: LaunchRequest, pending: Option<(u64, u64)>) {
        self.send_to_launcher(LauncherRequest::Launch {
            label: label.to_owned(),
            request,
            step: None,
            pending,
        });
    }

    /// Hand a watched launch to the worker: a routine step's, or a quick
    /// command's on its own.
    pub(super) fn request_step_launch(
        &mut self,
        label: &str,
        request: LaunchRequest,
        step: StepLaunch,
    ) {
        self.send_to_launcher(LauncherRequest::Launch {
            label: label.to_owned(),
            request,
            step: Some(step),
            pending: None,
        });
    }

    /// Ask the worker whether each path is there.
    pub(super) fn request_probe(&mut self, paths: Vec<String>) {
        if !paths.is_empty() {
            self.send_to_launcher(LauncherRequest::Probe(paths));
        }
    }

    /// Hand `request` to the worker, started first when it does not run: a
    /// module's own program starts none until it opens something.
    fn send_to_launcher(&mut self, request: LauncherRequest) {
        if !matches!(request, LauncherRequest::Probe(_)) {
            self.note_front_asked();
        }
        if self.workers.launcher.is_none() {
            if let Err(error) = self.spawn_launcher() {
                eprintln!("hexway: {error}");
            }
        }
        let sent = self.workers.launcher.as_ref().is_some_and(|launcher| launcher.request(request));
        if !sent {
            eprintln!("hexway: the launcher is not running; nothing was opened");
        }
    }

    /// The launches handed to the worker and not yet run, as a module's
    /// process waits for them: none once the worker has ended.
    pub(super) fn launches_awaited(&self) -> Awaited {
        let launcher = self.workers.launcher.as_ref();
        let asked = launcher.filter(|launcher| launcher.waiting.load(Ordering::SeqCst) > 0).and_then(|launcher| {
            *launcher.waiting_since.lock().unwrap_or_else(PoisonError::into_inner)
        });
        Awaited { asked, worker_ended: launcher.is_none_or(|launcher| launcher.worker.has_ended()) }
    }

    /// Take every launcher outcome: report failed launches, hand a routine's
    /// to the runner, and hand probe results to Start.
    pub(super) fn drain_launcher_outcomes(&mut self) {
        let Some(launcher) = &self.workers.launcher else {
            return;
        };
        for outcome in take_outcomes(&launcher.outcomes) {
            match outcome {
                LauncherOutcome::Launched {
                    step: Some(step),
                    outcome,
                    label,
                } => {
                    let report = match outcome {
                        LaunchOutcome::Launched { .. } if step.watch_exit => LaunchReport::Watching,
                        LaunchOutcome::Launched { .. } => LaunchReport::Started,
                        LaunchOutcome::Failed { code: CANCELLED } => LaunchReport::Declined,
                        LaunchOutcome::Failed { code } => {
                            LaunchReport::Failed(launch_failed(&label, code))
                        }
                    };
                    if let (
                        Some(ticket),
                        LaunchOutcome::Launched {
                            process_id: Some(id),
                        },
                    ) = (step.ticket, &outcome)
                    {
                        self.note_step_process(ticket, *id);
                    }
                    match step.ticket {
                        Some(ticket) => self.on_step_report(ticket, report),
                        None => self.on_command_report(&label, report),
                    }
                }
                LauncherOutcome::Launched {
                    outcome: LaunchOutcome::Launched { process_id },
                    ..
                } => self.note_launched_process(process_id),
                LauncherOutcome::Launched {
                    label,
                    outcome: LaunchOutcome::Failed { code },
                    ..
                } => eprintln!("hexway: {label} could not be opened (win32 error 0x{code:08X})"),
                LauncherOutcome::Exited {
                    ticket: Some(ticket),
                    code,
                    ..
                } => self.on_step_exit(ticket, code),
                LauncherOutcome::Exited {
                    ticket: None,
                    code: Some(code),
                    label,
                } if code != 0 => {
                    let reason = ended_with_code(code);
                    self.on_command_report(&label, LaunchReport::Failed(reason));
                }
                LauncherOutcome::Exited { .. } => {}
                LauncherOutcome::LaunchFailed(launch) => self.on_slot_launch_failed(launch),
                LauncherOutcome::ProcessEnded(launch) => self.on_slot_process_ended(launch),
                LauncherOutcome::Dropped => {}
                LauncherOutcome::Probed(results) => self.apply_path_probes(results),
                LauncherOutcome::Builtin { label, result } => self.on_builtin_result(&label, result),
                LauncherOutcome::JumpItem { target, run: JumpRun::Failed } => self.on_jump_item_failed(&target),
                LauncherOutcome::JumpItem { .. } => {}
            }
        }
    }
}
