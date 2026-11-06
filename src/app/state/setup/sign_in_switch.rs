//! Settings' Start with Windows switch, off the UI thread: reading the task
//! is a call into the Task Scheduler, and changing it registers or deletes
//! one, so a worker started on the first job does both and goes once
//! nothing it was handed waits. The switch shows the cached reading,
//! asked for when Settings opens, when About or Get started comes into
//! view, and after each change, so a change shows once its reading lands; a
//! change that fails says so on the status line and why on the error
//! stream. The worker stops with the others at quit, against their deadline.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::super::AppState;
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::start_with_windows::{SwitchJob, SwitchOutcome, SystemSignIn, serve_switch, task_may_name};
use crate::platform::SystemEvent;
use crate::ui::Page;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

/// The switch's worker and the queue it answers through.
pub(in crate::app) struct SignInWorker {
    pub(in crate::app) worker: RequestWorker<SwitchJob>,
    outcomes: OutcomeQueue<SwitchOutcome>,
}

/// Serve one job, on the worker, for this program.
fn serve(job: SwitchJob) -> SwitchOutcome {
    match std::env::current_exe() {
        Ok(program) => serve_switch(&mut SystemSignIn, &program, task_may_name(&program), job),
        // Unknown: the switch shows it unread, and a change says it failed.
        Err(error) => SwitchOutcome {
            failed: matches!(job, SwitchJob::Turn(_)).then(|| error.to_string()),
            ..SwitchOutcome::default()
        },
    }
}

impl AppState {
    /// Read Start with Windows again, unless a job's reading is on its way.
    pub(in crate::app::state) fn read_start_with_windows(&mut self) {
        if self.settings_app.sign_in.wants_read() {
            self.ask_start_with_windows(SwitchJob::Read);
        }
    }

    /// Read it again as About or Get started, the switch's pages, comes
    /// into view.
    pub(in crate::app::state) fn follow_start_with_windows_page(&mut self) {
        let page = self.settings_app.instance.as_ref().map(|instance| instance.view.page_shown());
        if self.settings_app.sign_in.page_came_into_view(matches!(page, Some(Page::About | Page::GetStarted))) {
            self.read_start_with_windows();
        }
    }

    /// Turn Start with Windows on or off; the switch follows once the
    /// reading after it lands.
    pub(in crate::app::state) fn set_start_with_windows(&mut self, on: bool) {
        self.ask_start_with_windows(SwitchJob::Turn(on));
    }

    fn ask_start_with_windows(&mut self, job: SwitchJob) {
        if self.workers.sign_in.is_none() {
            let outcomes = outcome_queue();
            let poster = self.host.handle().worker_poster();
            let notify = move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: Start with Windows could not be reported: {error}");
                }
            };
            match RequestWorker::spawn("sign-in", ServeOrder::InOrder, Arc::clone(&outcomes), notify, |job, _| serve(job)) {
                Ok(worker) => self.workers.sign_in = Some(SignInWorker { worker, outcomes }),
                Err(error) => {
                    eprintln!("hexway: the Start with Windows worker could not start: {error}");
                    return;
                }
            }
        }
        if self.workers.sign_in.as_ref().is_some_and(|sign_in| sign_in.worker.request(job)) {
            self.settings_app.sign_in.asked();
        }
    }

    /// Take what Settings' own workers finished: the setup file worker's,
    /// then the switch's.
    pub(in crate::app::state) fn drain_setup_workers(&mut self) {
        self.drain_setup_io();
        self.drain_start_with_windows();
    }

    /// Take what the worker finished: the switch shows the last reading, a
    /// failed change says so, and the worker goes once nothing waits.
    fn drain_start_with_windows(&mut self) {
        let Some(sign_in) = &self.workers.sign_in else {
            return;
        };
        let outcomes = take_outcomes(&sign_in.outcomes);
        if outcomes.is_empty() {
            return;
        }
        let mut waiting = true;
        for outcome in &outcomes {
            if let Some(line) = &outcome.said {
                eprintln!("{line}");
            }
            if let Some(reason) = &outcome.failed {
                eprintln!("hexway: Start with Windows was not changed: {reason}");
                self.announce_in_settings(Phrase::new(copy::START_WITH_WINDOWS_NOT_CHANGED), None);
            }
            waiting = self.settings_app.sign_in.landed(outcome);
        }
        if !waiting {
            self.workers.sign_in = None;
        }
        self.refresh_settings_window();
    }
}
