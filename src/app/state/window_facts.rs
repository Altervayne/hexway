//! The `window-facts` worker: what app a window belongs to, read off the UI
//! thread because the property store is a COM call that can wait on the
//! window's process. Requests are served in order and keyed by the window and
//! its generation, so an answer for a window that is gone, or whose handle now
//! names another, is dropped. A new window's button is held until its answer
//! arrives or a short wait ends, so it appears once, in its group.

// -- Std Imports --
use std::sync::Arc;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::timers::{FACTS_RETRY_TIMER, WINDOW_FACTS_TIMER};
use crate::app::request_worker::{
    OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes,
};
use crate::app::windows::model::FactsWanted;
use crate::app::windows::tracking_rules::{retry_wait, starts_facts_wait};
use crate::error::Error;
use crate::platform::{ForeignWindow, SystemEvent, WindowIdentity, window_identity};

/// How long a new window's button waits for its app.
const HELD_WINDOW_WAIT: Duration = Duration::from_millis(200);

/// One window's facts, as asked and as answered.
pub(in crate::app) struct FactsRequest {
    window: ForeignWindow,
    generation: u32,
    class_name: String,
}

pub(in crate::app) struct FactsOutcome {
    window: ForeignWindow,
    generation: u32,
    identity: WindowIdentity,
}

/// The facts worker and the queue it answers through.
pub(in crate::app) struct WindowFactsWorker {
    pub(in crate::app) worker: RequestWorker<FactsRequest>,
    outcomes: OutcomeQueue<FactsOutcome>,
    /// The wait for held windows is running.
    wait_armed: bool,
}

impl AppState {
    /// Start the facts worker.
    pub(super) fn spawn_window_facts_worker(&mut self) -> Result<(), Error> {
        let outcomes = outcome_queue();
        let poster = self.host.handle().worker_poster();
        let worker = RequestWorker::spawn(
            "window-facts",
            ServeOrder::InOrderPromptly,
            Arc::clone(&outcomes),
            move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: a window's app could not be reported: {error}");
                }
            },
            |request: FactsRequest, _| FactsOutcome {
                identity: window_identity(request.window, &request.class_name),
                window: request.window,
                generation: request.generation,
            },
        )
        .map_err(crate::app::Error::from)?;
        self.workers.window_facts = Some(WindowFactsWorker {
            worker,
            outcomes,
            wait_armed: false,
        });
        Ok(())
    }

    /// Ask for the facts of new windows, and start the wait that shows them
    /// regardless. The wait starts once for every window held: a later
    /// request, a new window's or a folder read again, never pushes it back.
    pub(super) fn request_window_facts(&mut self, wanted: Vec<FactsWanted>) {
        if wanted.is_empty() {
            return;
        }
        let Some(facts) = &mut self.workers.window_facts else {
            self.windows.model.release_held();
            return;
        };
        let mut asked = false;
        for wanted in wanted {
            asked |= facts.worker.request(FactsRequest {
                window: wanted.window,
                generation: wanted.generation,
                class_name: wanted.class_name,
            });
        }
        if !asked {
            self.windows.model.release_held();
            return;
        }
        let holds = self.windows.model.entries().iter().any(|entry| entry.held);
        if !starts_facts_wait(facts.wait_armed, holds) {
            return;
        }
        let scheduled = self
            .host
            .handle()
            .start_interval_timer(WINDOW_FACTS_TIMER, HELD_WINDOW_WAIT);
        facts.wait_armed = scheduled.is_ok();
        if scheduled.is_err() {
            self.windows.model.release_held();
        }
    }

    /// The wait for new windows' apps ended: show them all.
    pub(super) fn on_window_facts_wait_ended(&mut self) {
        self.host.handle().stop_timer(WINDOW_FACTS_TIMER);
        if let Some(facts) = &mut self.workers.window_facts {
            facts.wait_armed = false;
        }
        if self.windows.model.release_held() {
            self.refresh_window_lists();
        }
    }

    /// Take the worker's answers into the model.
    pub(super) fn drain_window_facts(&mut self) {
        let Some(facts) = &self.workers.window_facts else {
            return;
        };
        let mut changed = false;
        let mut unresolved = Vec::new();
        for outcome in take_outcomes(&facts.outcomes) {
            let window = outcome.window;
            changed |=
                self.windows
                    .model
                    .take_identity(window, outcome.generation, outcome.identity);
            match self.windows.model.unresolved_frame(window.bits()) {
                Some(wanted) => unresolved.push(wanted),
                None => self
                    .windows
                    .facts_retries
                    .retain(|(retry, _, _)| retry.window != window),
            }
        }
        for wanted in unresolved {
            self.schedule_facts_retry(wanted);
        }
        if changed {
            self.refresh_window_lists();
            self.check_window_wait(&[]);
        }
    }

    /// A Store frame's app is not known yet: ask again after 500 ms, then
    /// after 2 s, then leave it grouped as it is until it changes.
    fn schedule_facts_retry(&mut self, wanted: FactsWanted) {
        let retries = &mut self.windows.facts_retries;
        let earlier = retries
            .iter()
            .position(|(retry, _, _)| retry.window == wanted.window);
        let attempt = match earlier {
            Some(index) => retries.remove(index).1 + 1,
            None => 1,
        };
        let Some(wait) = retry_wait(attempt) else {
            return;
        };
        retries.push((wanted, attempt, Some(Instant::now() + wait)));
        self.arm_facts_retry();
    }

    fn arm_facts_retry(&mut self) {
        let next = self
            .windows
            .facts_retries
            .iter()
            .filter_map(|(_, _, due)| *due)
            .min();
        if let Some(due) = next {
            let wait = due.saturating_duration_since(Instant::now());
            let _ = self
                .host
                .handle()
                .start_interval_timer(FACTS_RETRY_TIMER, wait);
        }
    }

    /// Ask again for the frames whose retry is due; each waits for its answer,
    /// which schedules the next try if the app is still not known.
    pub(super) fn on_facts_retry(&mut self) {
        self.host.handle().stop_timer(FACTS_RETRY_TIMER);
        let now = Instant::now();
        let mut due = Vec::new();
        for (wanted, _, at) in &mut self.windows.facts_retries {
            if at.is_some_and(|at| at <= now) {
                *at = None;
                due.push(wanted.clone());
            }
        }
        if let Some(facts) = &self.workers.window_facts {
            for wanted in due {
                facts.worker.request(FactsRequest {
                    window: wanted.window,
                    generation: wanted.generation,
                    class_name: wanted.class_name,
                });
            }
        }
        self.arm_facts_retry();
    }
}
