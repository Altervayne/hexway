//! The capture worker: it grabs every screen asked for through GDI, off the
//! UI thread, and queues the frames for it. Frames travel through the
//! outcome queue, never a posted message: they are megabytes, and a post
//! carries only the signal. An outcome names the grab it answers, so one a
//! closed session asked for is dropped.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::platform::{GrabFailure, ImagePixels, ScreenRectangle, SystemEvent, WorkerPoster, grab_screen};

/// How long a grab may take before the trigger gives up on it.
pub(super) const GRAB_DEADLINE: Duration = Duration::from_secs(2);

/// One trigger's grab: its number, and when it is given up on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct GrabTicket {
    pub(super) serial: u64,
    due: Instant,
}

impl GrabTicket {
    pub(super) fn new(serial: u64, now: Instant) -> GrabTicket {
        GrabTicket { serial, due: now + GRAB_DEADLINE }
    }

    /// Whether the answer to grab `serial`, come at `now`, is this one's and
    /// in time.
    pub(super) fn takes(self, serial: u64, now: Instant) -> bool {
        serial == self.serial && !self.expired(now)
    }

    pub(super) fn expired(self, now: Instant) -> bool {
        now >= self.due
    }

    /// How long until it is given up on.
    pub(super) fn remaining(self, now: Instant) -> Duration {
        self.due.saturating_duration_since(now)
    }
}

/// Every screen of one trigger, by their bounds on the desktop.
pub(super) struct GrabRequest {
    pub(super) serial: u64,
    pub(super) screens: Vec<ScreenRectangle>,
}

/// Each screen's pixels, in the order asked.
pub(super) struct GrabOutcome {
    pub(super) serial: u64,
    pub(super) frames: Vec<Result<ImagePixels, GrabFailure>>,
}

/// The running worker and what it queued.
pub(super) struct CaptureWorker {
    worker: RequestWorker<GrabRequest>,
    outcomes: OutcomeQueue<GrabOutcome>,
}

impl CaptureWorker {
    /// Start the worker; each answer wakes the UI thread through `poster`.
    pub(super) fn spawn(poster: WorkerPoster) -> Result<CaptureWorker, WorkerSpawnError> {
        let outcomes = outcome_queue();
        let worker = RequestWorker::spawn(
            "capture",
            ServeOrder::InOrderPromptly,
            std::sync::Arc::clone(&outcomes),
            move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: the frozen screens could not be handed over: {error}");
                }
            },
            |request: GrabRequest, _| GrabOutcome {
                serial: request.serial,
                frames: request.screens.into_iter().map(grab_screen).collect(),
            },
        )?;
        Ok(CaptureWorker { worker, outcomes })
    }

    /// Ask for a grab. Returns false when the worker has stopped.
    pub(super) fn request(&self, request: GrabRequest) -> bool {
        self.worker.request(request)
    }

    /// The grabs answered since the last look.
    pub(super) fn answered(&self) -> Vec<GrabOutcome> {
        take_outcomes(&self.outcomes)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GRAB_DEADLINE, GrabTicket};
    use std::time::{Duration, Instant};

    #[test]
    fn a_grab_is_taken_only_by_its_own_answer_and_only_in_time() {
        let asked = Instant::now();
        let ticket = GrabTicket::new(7, asked);
        assert!(ticket.takes(7, asked + Duration::from_millis(300)), "its answer, in time");
        assert!(!ticket.takes(6, asked), "an older trigger's answer is dropped");
        assert!(!ticket.takes(7, asked + GRAB_DEADLINE), "a late answer is dropped");
        assert!(!ticket.expired(asked + Duration::from_millis(1999)));
        assert!(ticket.expired(asked + GRAB_DEADLINE + Duration::from_millis(1)));
        assert_eq!(ticket.remaining(asked + Duration::from_millis(500)), Duration::from_millis(1500));
        assert_eq!(ticket.remaining(asked + Duration::from_secs(5)), Duration::ZERO);
    }
}
