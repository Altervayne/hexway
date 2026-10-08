//! The `arranger` worker: every request that acts on another process's window
//! besides activation (minimize, close) runs here, never on the UI thread. A
//! window whose thread stops pumping can hold a synchronous call forever, so
//! the UI thread keeps when each request went out (`ArrangerWatch`); one
//! unanswered for 3 s marks the worker stuck, and it is left to the process
//! exit while a fresh one takes over. An answer from a worker that was
//! replaced carries an old generation and is dropped. A window that refuses
//! Hexway's messages (one run as administrator) is found before a request is
//! sent when it can be, and is said at once on the run chip, never silently;
//! a request no sign of the window answers within a second is said too.

// -- Std Imports --
use std::sync::Arc;
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::timers::{ARRANGER_WATCHDOG_TIMER, REQUEST_ANSWER_TIMER};
use crate::app::arranger_watch::{ArrangerWatch, STUCK_AFTER};
use crate::app::request_worker::{
    OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes,
};
use crate::app::windows::bar_place::program_name;
use crate::app::windows::identity::program_path;
use crate::app::windows::request_follow::{
    ArrangeAct, ArrangeRoute, Unanswered, arrange_route, unanswered_notice,
};
use crate::error::Error;
use crate::platform::{
    ForeignWindow, PostedRequest, SystemEvent, accepts_messages, request_close, request_minimize,
};

pub(in crate::app) struct ArrangeRequest {
    worker_generation: u64,
    window: ForeignWindow,
    act: ArrangeAct,
}

pub(in crate::app) struct ArrangeOutcome {
    worker_generation: u64,
    window: ForeignWindow,
    act: ArrangeAct,
    result: PostedRequest,
}

/// The arranger and what the UI thread keeps of it.
pub(in crate::app) struct Arranger {
    pub(in crate::app) worker: RequestWorker<ArrangeRequest>,
    outcomes: OutcomeQueue<ArrangeOutcome>,
    watch: ArrangerWatch,
}

impl AppState {
    /// Start an arranger, the first or a replacement for a stuck one.
    pub(super) fn spawn_arranger(&mut self) -> Result<(), Error> {
        let mut watch = ArrangerWatch::default();
        if let Some(stuck) = &mut self.workers.arranger {
            std::mem::swap(&mut watch, &mut stuck.watch);
            watch.replaced();
        }
        let outcomes = outcome_queue();
        let poster = self.host.handle().worker_poster();
        let worker = RequestWorker::spawn(
            "arranger",
            ServeOrder::InOrder,
            Arc::clone(&outcomes),
            move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: a window request could not be reported: {error}");
                }
            },
            |request: ArrangeRequest, _| ArrangeOutcome {
                result: match request.act {
                    ArrangeAct::Minimize => request_minimize(request.window),
                    ArrangeAct::Close => request_close(request.window),
                },
                worker_generation: request.worker_generation,
                window: request.window,
                act: request.act,
            },
        )
        .map_err(crate::app::Error::from)?;
        if let Some(mut stuck) = self.workers.arranger.take() {
            stuck.worker.signal_stop();
            stuck.worker.finish_by(Instant::now());
        }
        self.workers.arranger = Some(Arranger {
            worker,
            outcomes,
            watch,
        });
        Ok(())
    }

    /// Ask the arranger to act on `window`. A window that refuses Hexway's
    /// messages is said at once and sent nothing; a request sent is followed
    /// until the window answers it.
    pub(super) fn arrange(&mut self, window: ForeignWindow, act: ArrangeAct) {
        match arrange_route(window.is_alive(), accepts_messages(window)) {
            ArrangeRoute::Drop => return,
            ArrangeRoute::Refused => {
                self.report_refused(window, act);
                return;
            }
            ArrangeRoute::Send => {}
        }
        let now = Instant::now();
        self.windows.follow.sent(window, act, now);
        self.arm_request_answer();
        let Some(arranger) = &mut self.workers.arranger else {
            return;
        };
        let request = ArrangeRequest {
            worker_generation: arranger.watch.generation(),
            window,
            act,
        };
        if !arranger.worker.request(request) {
            return;
        }
        if arranger.watch.sent(now) {
            let _ = self
                .host
                .handle()
                .start_interval_timer(ARRANGER_WATCHDOG_TIMER, STUCK_AFTER);
        }
    }

    /// A window refused a request: remember it, so the menus say why, and say
    /// so now on the run chip.
    pub(super) fn report_refused(&mut self, window: ForeignWindow, act: ArrangeAct) {
        if !self.windows.refused.contains(&window) {
            self.windows.refused.push(window);
        }
        let name = self.arranged_name(window);
        let verb = act.verb();
        self.say_on_chip(
            name.clone(),
            format!("{name} runs as administrator: {verb} it from its own window."),
        );
    }

    /// Wait for the next request to run out of time, if any is out.
    fn arm_request_answer(&mut self) {
        if let Some(due) = self.windows.follow.next_due() {
            let wait = due.saturating_duration_since(Instant::now());
            let _ = self
                .host
                .handle()
                .start_interval_timer(REQUEST_ANSWER_TIMER, wait);
        }
    }

    /// Say each request no sign of its window answered in time, as
    /// `unanswered_notice` decides: a window not responding acts once it
    /// recovers, since the request waits in its queue; a minimize may have
    /// been dropped unseen; a close may be waiting on the app's own question.
    pub(super) fn on_request_answer_timer(&mut self) {
        self.host.handle().stop_timer(REQUEST_ANSWER_TIMER);
        for (window, act) in self.windows.follow.overdue(Instant::now()) {
            if !window.is_alive() {
                continue;
            }
            let hung = self
                .windows
                .model
                .entry_of(window)
                .is_some_and(|entry| entry.reading.flags.hung);
            let Some(notice) = unanswered_notice(act, hung) else {
                continue;
            };
            let name = self.arranged_name(window);
            let verb = act.verb();
            let line = match notice {
                Unanswered::NotResponding => {
                    format!("{name} is not responding: it will {verb} if it recovers.")
                }
                Unanswered::MaybeAdministrator => {
                    format!("{name} did not respond; it may run as administrator.")
                }
            };
            self.say_on_chip(name, line);
        }
        self.arm_request_answer();
    }

    /// The name a window's notice gives it: its app's, else its program's.
    fn arranged_name(&self, window: ForeignWindow) -> String {
        self.windows
            .model
            .entry_of(window)
            .map(|entry| {
                self.windows.lookup.app_of(entry).map_or_else(
                    || program_name(program_path(entry)),
                    |app| app.display_name.clone(),
                )
            })
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "The window".to_owned())
    }

    /// Say `line` about `name` on the run chip, and on the error stream.
    fn say_on_chip(&mut self, name: String, line: String) {
        eprintln!("hexway: {line}");
        self.runs.runner.notify(&name, line, Instant::now());
        self.after_runner_input(Vec::new());
    }

    /// Take the arranger's answers, saying which windows refused.
    pub(super) fn drain_arranger(&mut self) {
        let Some(arranger) = &mut self.workers.arranger else {
            return;
        };
        let mut refused = Vec::new();
        for outcome in take_outcomes(&arranger.outcomes) {
            if arranger.watch.answered(outcome.worker_generation)
                && outcome.result == PostedRequest::Refused
            {
                refused.push((outcome.window, outcome.act));
            }
        }
        if arranger.watch.is_idle() {
            self.host.handle().stop_timer(ARRANGER_WATCHDOG_TIMER);
        }
        for (window, act) in refused {
            self.report_refused(window, act);
        }
    }

    /// The watchdog's tick: replace a worker whose oldest request has waited
    /// too long, else wait for it again.
    pub(super) fn on_arranger_watchdog(&mut self) {
        let Some(arranger) = &self.workers.arranger else {
            self.host.handle().stop_timer(ARRANGER_WATCHDOG_TIMER);
            return;
        };
        if !arranger.watch.is_stuck(Instant::now()) {
            if arranger.watch.is_idle() {
                self.host.handle().stop_timer(ARRANGER_WATCHDOG_TIMER);
            }
            return;
        }
        self.host.handle().stop_timer(ARRANGER_WATCHDOG_TIMER);
        if let Err(error) = self.spawn_arranger() {
            eprintln!("hexway: the arranger could not be replaced: {error}");
        }
    }
}
