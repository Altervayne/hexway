//! What the arranger worker is asked and answers: a posted minimize or close,
//! or a placement, each naming the window by its token, and a placement also
//! by the generation the model gave the window and the routine step it serves.
//! Serving takes the placement call as a parameter, so a call that never
//! returns can stand in for a hung window.

// -- Crate Imports --
use crate::app::routine::Ticket;
use crate::app::windows::request_follow::ArrangeAct;
use crate::platform::{
    ForeignWindow, PlaceOutcome, PlaceTarget, PostedRequest, request_close, request_minimize,
};

/// One job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum ArrangeJob {
    Post(ArrangeAct),
    Place {
        /// The step it serves; `None` for a placement made again after the
        /// window moved itself back.
        ticket: Option<Ticket>,
        generation: u32,
        target: PlaceTarget,
    },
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
    Posted(ArrangeAct, PostedRequest),
    Placed {
        ticket: Option<Ticket>,
        generation: u32,
        target: PlaceTarget,
        outcome: PlaceOutcome,
    },
}

/// An answer, from the worker of `worker_generation`.
#[derive(Clone, Debug)]
pub(in crate::app) struct ArrangeOutcome {
    pub(in crate::app) worker_generation: u64,
    pub(in crate::app) window: ForeignWindow,
    pub(in crate::app) result: ArrangeResult,
}

/// Serve one job, placing through `place`.
pub(in crate::app) fn serve_arrangement(
    request: ArrangeRequest,
    place: impl Fn(ForeignWindow, &PlaceTarget) -> PlaceOutcome,
) -> ArrangeOutcome {
    let window = request.window;
    let result = match request.job {
        ArrangeJob::Post(act) => ArrangeResult::Posted(
            act,
            match act {
                ArrangeAct::Minimize => request_minimize(window),
                ArrangeAct::Close => request_close(window),
            },
        ),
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
    use crate::app::request_worker::{RequestWorker, ServeOrder, outcome_queue, take_outcomes};
    use crate::platform::{
        ForeignWindow, PlaceFrame, PlaceOutcome, PlaceState, PlaceTarget, ScreenRectangle,
    };
    use std::sync::atomic::AtomicBool;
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
                serve_arrangement(request, |_, _| {
                    let channels = held.lock().unwrap();
                    let _ = channels.0.send(());
                    let _ = channels.1.recv();
                    PLACED
                })
            },
        )
        .expect("the worker starts");
        (worker, outcomes)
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
            |request: ArrangeRequest, _: &AtomicBool| serve_arrangement(request, |_, _| PLACED),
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
