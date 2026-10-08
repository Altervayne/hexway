//! The arranger's watchdog, apart from any window: when each request went out,
//! which worker it went to, and whether the oldest unanswered one has waited
//! long enough to call the worker stuck. A stuck worker is replaced; an
//! answer from the one it replaced carries the old generation and is dropped.

// -- Std Imports --
use std::time::{Duration, Instant};

/// How long a request may go unanswered before the worker counts as stuck.
pub(in crate::app) const STUCK_AFTER: Duration = Duration::from_secs(3);

/// The requests out to the current arranger.
#[derive(Debug, Default)]
pub(in crate::app) struct ArrangerWatch {
    /// Bumped each time a worker is replaced.
    generation: u64,
    /// When each unanswered request went out, oldest first.
    sent: Vec<Instant>,
}

impl ArrangerWatch {
    pub(in crate::app) fn generation(&self) -> u64 {
        self.generation
    }

    /// A request went out at `now`. Returns whether it is the only one out,
    /// so the watchdog needs arming.
    pub(in crate::app) fn sent(&mut self, now: Instant) -> bool {
        self.sent.push(now);
        self.sent.len() == 1
    }

    /// An answer came from the worker of `generation`. Returns whether it is
    /// the current worker's, and so counts.
    pub(in crate::app) fn answered(&mut self, generation: u64) -> bool {
        if generation != self.generation {
            return false;
        }
        if !self.sent.is_empty() {
            self.sent.remove(0);
        }
        true
    }

    /// Whether nothing is out.
    pub(in crate::app) fn is_idle(&self) -> bool {
        self.sent.is_empty()
    }

    /// Whether the oldest request has waited too long at `now`.
    pub(in crate::app) fn is_stuck(&self, now: Instant) -> bool {
        self.sent
            .first()
            .is_some_and(|sent| now.saturating_duration_since(*sent) >= STUCK_AFTER)
    }

    /// The worker was replaced: what was out to it is forgotten.
    pub(in crate::app) fn replaced(&mut self) {
        self.generation += 1;
        self.sent.clear();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ArrangerWatch, STUCK_AFTER};
    use crate::app::request_worker::{RequestWorker, ServeOrder, outcome_queue, take_outcomes};
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    #[test]
    fn a_call_that_never_returns_marks_the_worker_stuck_and_its_late_answer_is_dropped() {
        let (release, held) = channel::<()>();
        let held = std::sync::Mutex::new(held);
        let outcomes = outcome_queue();
        let mut worker = RequestWorker::spawn(
            "test-arranger",
            ServeOrder::InOrder,
            Arc::clone(&outcomes),
            || {},
            move |generation: u64, _: &AtomicBool| {
                // The call a hung window holds: it returns only when released.
                let _ = held.lock().unwrap().recv();
                generation
            },
        )
        .expect("the worker starts");
        let mut watch = ArrangerWatch::default();
        let start = Instant::now();
        assert!(watch.sent(start));
        assert!(worker.request(watch.generation()));
        assert!(!watch.is_stuck(start + Duration::from_secs(1)));
        assert!(watch.is_stuck(start + STUCK_AFTER));
        worker.signal_stop();
        worker.finish_by(Instant::now());
        watch.replaced();
        assert!(watch.is_idle());
        release.send(()).expect("the stuck call is released");
        let deadline = Instant::now() + Duration::from_secs(5);
        while outcomes.lock().unwrap().is_empty() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        for late in take_outcomes(&outcomes) {
            assert!(
                !watch.answered(late),
                "the replaced worker's answer counts for nothing"
            );
        }
    }

    #[test]
    fn an_answer_from_a_replaced_worker_never_clears_the_new_workers_request() {
        let mut watch = ArrangerWatch::default();
        let start = Instant::now();
        let replaced = watch.generation();
        watch.sent(start);
        watch.replaced();
        assert_ne!(watch.generation(), replaced);
        assert!(watch.sent(start + Duration::from_secs(4)));
        assert!(!watch.answered(replaced));
        assert!(!watch.is_idle(), "the new worker's request is still out");
        assert!(watch.answered(watch.generation()));
        assert!(watch.is_idle());
    }

    #[test]
    fn answers_from_the_current_worker_clear_what_is_out_oldest_first() {
        let mut watch = ArrangerWatch::default();
        let start = Instant::now();
        assert!(watch.sent(start));
        assert!(!watch.sent(start + Duration::from_secs(2)));
        assert!(watch.answered(0));
        assert!(
            !watch.is_stuck(start + STUCK_AFTER),
            "the newer request has not waited"
        );
        assert!(watch.answered(0));
        assert!(watch.is_idle());
    }
}
