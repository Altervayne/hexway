//! What the arranger worker is asked and answers: a minimize or close, each a
//! chain of posted calls that stops at the first one taken, or a placement,
//! each naming the window by its token, and a placement also by the generation
//! the model gave the window and the routine step it serves. Serving takes
//! the placement call as a parameter, so a call that never returns can stand
//! in for a hung window. A hive switch's steps, a drag's raise and a late
//! maximize come here too.

// -- Std Imports --
use std::sync::atomic::AtomicU64;

// -- Crate Imports --
use crate::app::hives::hive_steps::{HiveStep, HiveStepOutcome, serve_hive_step};
use crate::app::hives::lift::lift_quietly;
use crate::app::routine::Ticket;
use crate::app::windows::request_follow::ArrangeAct;
use crate::platform::{
    ForeignWindow, PlaceOutcome, PlaceState, PlaceTarget, PostAnswer, QuietOutcome, SavedPlacement,
    maximize_in_front, request_close, request_minimize, restore_quietly,
};

/// One job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum ArrangeJob {
    /// A minimize or close; `elevated` says the probe found a window run as
    /// administrator, and comes back with the answer.
    Post {
        act: ArrangeAct,
        elevated: bool,
    },
    Place {
        /// The step it serves; `None` for a placement made again after the
        /// window moved itself back.
        ticket: Option<Ticket>,
        generation: u32,
        target: PlaceTarget,
    },
    /// Place a window the person chose in its menu and gave the front just
    /// before: a maximize waits for the front to reach it. Only such a window
    /// waits, so a long run of placements never holds the worker up.
    PlaceInFront {
        generation: u32,
        target: PlaceTarget,
    },
    /// One step of the hive switch or put back numbered `switch`.
    Hive {
        switch: u64,
        step: HiveStep,
    },
    /// Bring the window a drag rests over back from minimized and lift it,
    /// without activating it.
    Raise,
    /// Maximize a window put back maximized while not in front, now it has
    /// come forward, with its own record, while it still fills its screen.
    Maximize(SavedPlacement),
}

/// A job for the worker of `worker_generation`.
#[derive(Clone, Debug)]
pub(in crate::app) struct ArrangeRequest {
    pub(in crate::app) worker_generation: u64,
    pub(in crate::app) window: ForeignWindow,
    pub(in crate::app) job: ArrangeJob,
}

/// What a job did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum ArrangeResult {
    /// A minimize or close, and how its chain of calls ended.
    Posted {
        act: ArrangeAct,
        /// The probe found a window run as administrator.
        elevated: bool,
        answer: PostAnswer,
    },
    Placed {
        ticket: Option<Ticket>,
        generation: u32,
        target: PlaceTarget,
        outcome: PlaceOutcome,
    },
    Hive {
        switch: u64,
        step: HiveStep,
        outcome: HiveStepOutcome,
    },
    Raised(QuietOutcome),
    /// `None`: it was not in front, or no longer filled its screen.
    Maximized(Option<QuietOutcome>),
}

/// An answer, from the worker of `worker_generation`.
#[derive(Clone, Debug)]
pub(in crate::app) struct ArrangeOutcome {
    pub(in crate::app) worker_generation: u64,
    pub(in crate::app) window: ForeignWindow,
    pub(in crate::app) result: ArrangeResult,
}

/// Serve one job, placing through `place` and waiting through
/// `wait_for_front`; a hive step runs only while its switch is the one
/// `live_switch` holds.
pub(in crate::app) fn serve_arrangement(
    request: ArrangeRequest,
    place: impl Fn(ForeignWindow, &PlaceTarget) -> PlaceOutcome,
    wait_for_front: impl Fn(),
    live_switch: &AtomicU64,
) -> ArrangeOutcome {
    let window = request.window;
    let result = match request.job {
        ArrangeJob::Post { act, elevated } => ArrangeResult::Posted {
            act,
            elevated,
            answer: match act {
                ArrangeAct::Minimize => request_minimize(window),
                ArrangeAct::Close => request_close(window),
            },
        },
        ArrangeJob::Place {
            ticket,
            generation,
            target,
        } => ArrangeResult::Placed {
            outcome: place(window, &target),
            ticket,
            generation,
            target,
        },
        ArrangeJob::PlaceInFront { generation, target } => {
            if target.state == PlaceState::Maximized {
                wait_for_front();
            }
            ArrangeResult::Placed { outcome: place(window, &target), ticket: None, generation, target }
        }
        ArrangeJob::Hive { switch, step } => ArrangeResult::Hive {
            outcome: serve_hive_step(window, &step, switch, live_switch, &place),
            switch,
            step,
        },
        ArrangeJob::Raise => ArrangeResult::Raised(match restore_quietly(window) {
            QuietOutcome::Done => lift_quietly(window),
            refused => refused,
        }),
        ArrangeJob::Maximize(placement) => {
            ArrangeResult::Maximized(maximize_in_front(window, &placement, true))
        }
    };
    ArrangeOutcome {
        worker_generation: request.worker_generation,
        window,
        result,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ArrangeJob, ArrangeRequest, ArrangeResult, serve_arrangement};
    use crate::app::arranger_watch::{ArrangerWatch, STUCK_AFTER};
    use crate::app::hives::hive_steps::HiveStep;
    use crate::app::request_worker::{RequestWorker, ServeOrder, outcome_queue, take_outcomes};
    use crate::platform::{
        ForeignWindow, PlaceFrame, PlaceOutcome, PlaceState, PlaceTarget, ScreenRectangle,
    };
    use std::cell::Cell;
    use std::sync::atomic::{AtomicBool, AtomicU64};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn placement(worker_generation: u64, bits: isize) -> ArrangeRequest {
        ArrangeRequest {
            worker_generation,
            window: ForeignWindow::for_test(bits, 7),
            job: ArrangeJob::Place {
                ticket: None,
                generation: 1,
                target: PlaceTarget {
                    screen: "\\\\.\\DISPLAY1".to_owned(),
                    frame: PlaceFrame::Fractions([0, 0, 5000, 10000]),
                    state: PlaceState::Normal,
                },
            },
        }
    }

    /// No hive switch is live in these tests.
    static NO_SWITCH: AtomicU64 = AtomicU64::new(0);

    const PLACED: PlaceOutcome = PlaceOutcome::Placed(ScreenRectangle {
        left: 0,
        top: 0,
        right: 960,
        bottom: 1040,
    });

    /// A worker whose placement call says it began on `entered`, then holds
    /// until `held` is released, as a hung window's thread holds
    /// `SetWindowPos`.
    fn stuck_worker(
        entered: Sender<()>,
        held: Receiver<()>,
    ) -> (
        RequestWorker<ArrangeRequest>,
        crate::app::request_worker::OutcomeQueue<super::ArrangeOutcome>,
    ) {
        let outcomes = outcome_queue();
        let held = Mutex::new((entered, held));
        let worker = RequestWorker::spawn(
            "test-arranger-stuck",
            ServeOrder::InOrder,
            Arc::clone(&outcomes),
            || {},
            move |request: ArrangeRequest, _: &AtomicBool| {
                serve_arrangement(
                    request,
                    |_, _| {
                        let channels = held.lock().unwrap();
                        let _ = channels.0.send(());
                        let _ = channels.1.recv();
                        PLACED
                    },
                    || {},
                    &NO_SWITCH,
                )
            },
        )
        .expect("the worker starts");
        (worker, outcomes)
    }

    /// Serve `jobs` in their order; how many placements and how many waits
    /// for the front it took.
    fn served(jobs: Vec<ArrangeJob>) -> (usize, usize) {
        let (placed, waited) = (Cell::new(0), Cell::new(0));
        for job in jobs {
            let request = ArrangeRequest { worker_generation: 0, window: ForeignWindow::for_test(10, 7), job };
            let place = |_: ForeignWindow, _: &PlaceTarget| {
                placed.set(placed.get() + 1);
                PLACED
            };
            serve_arrangement(request, place, || waited.set(waited.get() + 1), &NO_SWITCH);
        }
        (placed.get(), waited.get())
    }

    fn maximized() -> PlaceTarget {
        PlaceTarget { screen: "\\\\.\\DISPLAY1".to_owned(), frame: PlaceFrame::Kept, state: PlaceState::Maximized }
    }

    #[test]
    fn a_long_run_of_maximized_windows_with_nothing_in_front_never_waits() {
        let hive = |_| ArrangeJob::Hive { switch: 0, step: HiveStep::Maximize { screen: maximized().screen, placement: None } };
        assert_eq!(served((0..60).map(hive).collect()), (60, 0), "a hive");
        let routine = |_| ArrangeJob::Place { ticket: None, generation: 1, target: maximized() };
        assert_eq!(served((0..60).map(routine).collect()), (60, 0), "a routine");
    }

    #[test]
    fn only_a_maximize_chosen_in_a_windows_menu_waits_for_the_front_and_once() {
        let chosen = |target| ArrangeJob::PlaceInFront { generation: 1, target };
        assert_eq!(served(vec![chosen(maximized())]), (1, 1));
        let snapped = PlaceTarget { state: PlaceState::Normal, ..maximized() };
        assert_eq!(served(vec![chosen(snapped)]), (1, 0));
    }

    #[test]
    fn a_stuck_placement_is_replaced_and_only_the_fresh_workers_answer_counts() {
        let (release, held) = channel::<()>();
        let (entered, began) = channel::<()>();
        let (mut stuck, stuck_outcomes) = stuck_worker(entered, held);
        let mut watch = ArrangerWatch::default();
        let start = Instant::now();
        watch.sent(start);
        assert!(stuck.request(placement(watch.generation(), 10)));
        began
            .recv_timeout(Duration::from_secs(5))
            .expect("the placement call begins");
        assert!(watch.is_stuck(start + STUCK_AFTER));
        stuck.signal_stop();
        stuck.finish_by(Instant::now());
        watch.replaced();

        let fresh_outcomes = outcome_queue();
        let fresh = RequestWorker::spawn(
            "test-arranger-fresh",
            ServeOrder::InOrder,
            Arc::clone(&fresh_outcomes),
            || {},
            |request: ArrangeRequest, _: &AtomicBool| {
                serve_arrangement(request, |_, _| PLACED, || {}, &NO_SWITCH)
            },
        )
        .expect("the fresh worker starts");
        watch.sent(Instant::now());
        assert!(fresh.request(placement(watch.generation(), 11)));
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut answered = Vec::new();
        while answered.is_empty() && Instant::now() < deadline {
            answered = take_outcomes(&fresh_outcomes);
            std::thread::sleep(Duration::from_millis(5));
        }
        let [fresh_answer] = &answered[..] else {
            panic!("the fresh worker answers once, got {}", answered.len());
        };
        assert!(watch.answered(fresh_answer.worker_generation));
        assert!(matches!(
            fresh_answer.result,
            ArrangeResult::Placed { outcome, .. } if outcome == PLACED
        ));
        assert!(watch.is_idle());

        release.send(()).expect("the hung call returns at last");
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut late = Vec::new();
        while late.is_empty() && Instant::now() < deadline {
            late = take_outcomes(&stuck_outcomes);
            std::thread::sleep(Duration::from_millis(5));
        }
        for outcome in late {
            assert!(
                !watch.answered(outcome.worker_generation),
                "the stuck worker's late placement counts for nothing"
            );
        }
        drop(fresh);
    }
}
