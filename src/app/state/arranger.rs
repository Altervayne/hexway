//! The `arranger` worker: every request that acts on another process's window
//! besides activation (minimize, close, placement) runs here, never on the UI
//! thread. A window whose thread stops pumping can hold a synchronous call
//! forever, so the UI thread keeps when each request went out
//! (`ArrangerWatch`); one unanswered for 3 s marks the worker stuck, and it is
//! left to the process exit while a fresh one takes over. An answer from a
//! worker that was replaced carries an old generation and is dropped. A window
//! that refuses Hexway's messages (one run as administrator) is still asked:
//! each request is a chain of calls, and only when every call was refused is
//! it said on the run chip, never silently; a request no sign of the window
//! answers within a second is said too.

// -- Std Imports --
use std::sync::Arc;
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::hive_words::STOP_NOT_RESPONDING;
use super::timers::ARRANGER_WATCHDOG_TIMER;
use crate::app::arranger_jobs::{
    ArrangeJob, ArrangeOutcome, ArrangeRequest, ArrangeResult, serve_arrangement,
};
use crate::app::arranger_watch::{ArrangerWatch, STUCK_AFTER};
use crate::app::request_worker::{
    OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes,
};
use crate::app::windows::request_follow::{
    ArrangeAct, ArrangeRoute, PostedNext, arrange_route, posted_next,
};
use crate::error::Error;
use crate::platform::{ForeignWindow, SystemEvent, accepts_messages, place_window, wait_for_a_front};
use crate::ui::copy::Phrase;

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
        let live = Arc::clone(&self.hives.live);
        let worker = RequestWorker::spawn(
            "arranger",
            ServeOrder::InOrder,
            Arc::clone(&outcomes),
            move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: a window request could not be reported: {error}");
                }
            },
            move |request: ArrangeRequest, _| serve_arrangement(request, place_window, wait_for_a_front, &live),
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

    /// Ask the arranger to act on `window`. A window run as administrator is
    /// asked too, since the messages a minimize or close uses may pass where
    /// the probe's does not; the probe only picks what follows. A request sent
    /// is followed until the window answers it; a close is not sent while one
    /// waits.
    pub(super) fn arrange(&mut self, window: ForeignWindow, act: ArrangeAct) {
        let closing = self.windows.follow.is_pending(window, ArrangeAct::Close);
        let route = arrange_route(window.is_alive(), accepts_messages(window), act, closing);
        let ArrangeRoute::Send { elevated, follow } = route else {
            return;
        };
        if follow {
            self.windows.follow.sent(window, act, Instant::now());
            self.arm_request_answer();
        }
        self.send_arrangement(window, ArrangeJob::Post { act, elevated });
    }

    /// Send `job` for `window` to the arranger, and watch for its answer.
    pub(super) fn send_arrangement(&mut self, window: ForeignWindow, job: ArrangeJob) -> bool {
        let now = Instant::now();
        let Some(arranger) = &mut self.workers.arranger else {
            return false;
        };
        let request = ArrangeRequest {
            worker_generation: arranger.watch.generation(),
            window,
            job,
        };
        if !arranger.worker.request(request) {
            return false;
        }
        if arranger.watch.sent(now) {
            let _ = self
                .host
                .handle()
                .start_interval_timer(ARRANGER_WATCHDOG_TIMER, STUCK_AFTER);
        }
        true
    }

    /// Take the arranger's answers: say which windows refused, and hand each
    /// placement to the run it serves.
    pub(super) fn drain_arranger(&mut self) {
        let Some(arranger) = &mut self.workers.arranger else {
            return;
        };
        let answered: Vec<ArrangeOutcome> = take_outcomes(&arranger.outcomes)
            .into_iter()
            .filter(|outcome| arranger.watch.answered(outcome.worker_generation))
            .collect();
        if arranger.watch.is_idle() {
            self.host.handle().stop_timer(ARRANGER_WATCHDOG_TIMER);
        }
        for outcome in answered {
            match outcome.result {
                ArrangeResult::Posted { act, elevated, answer } => {
                    let next = posted_next(act, elevated, answer);
                    match next {
                        PostedNext::Report => {
                            if next.marks_refused() {
                                self.remember_refused(outcome.window);
                            }
                            self.windows.follow.forget(outcome.window);
                            self.say_refused(outcome.window, act);
                        }
                        PostedNext::Watch { fallback } => self.watch_minimize(outcome.window, fallback),
                        PostedNext::Nothing => {}
                    }
                }
                ArrangeResult::Placed {
                    ticket,
                    generation,
                    target,
                    outcome: placed,
                } => self.on_placement(outcome.window, generation, ticket, target, placed),
                ArrangeResult::Hive {
                    switch,
                    step,
                    outcome: done,
                } => self.on_hive_step(outcome.window, switch, &step, done),
                ArrangeResult::Raised(_) | ArrangeResult::Maximized(_) => {}
            }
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
        // The steps the stuck worker held are gone with it.
        self.drop_menu_placements();
        self.stop_switch(Phrase::new(STOP_NOT_RESPONDING));
    }
}
