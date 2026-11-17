//! The capture worker: it grabs every screen asked for through GDI, off the
//! UI thread, and queues the frames for it. Frames travel through the
//! outcome queue, never a posted message: they are megabytes, and a post
//! carries only the signal. An outcome names the grab it answers, so one a
//! closed session asked for is dropped. Hexsnap asks it too for the visual
//! boxes of frames on show, read from pixels it shares with the session.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::platform::{GrabFailure, ImagePixels, ScreenRectangle, SystemEvent, WorkerPoster, grab_screen};
use crate::screen_tools::{BoxIndex, Frame};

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

/// The frames of grab `serial` whose visual boxes are read, in their order.
pub(super) struct BoxRequest {
    pub(super) serial: u64,
    pub(super) frames: Vec<Frame<ImagePixels>>,
}

/// What the worker is asked.
enum CaptureRequest {
    Grab(GrabRequest),
    Boxes(BoxRequest),
}

/// What the worker answers: a grab, or the boxes of each frame of grab
/// `serial`, in the frames' order.
pub(super) enum CaptureOutcome {
    Grabbed(GrabOutcome),
    Boxes { serial: u64, indexes: Vec<BoxIndex> },
}

/// The running worker, what it queued, and the grab whose frames are on
/// show, whose boxes alone are worth reading: 0 for none.
pub(super) struct CaptureWorker {
    worker: RequestWorker<CaptureRequest>,
    outcomes: OutcomeQueue<CaptureOutcome>,
    on_show: Arc<AtomicU64>,
}

/// Answer `request`, grabbing with `grab`. Boxes of a grab no longer on
/// show are not read, or no further than the frame under way, so a grab
/// never waits behind them.
fn serve(request: CaptureRequest, on_show: &AtomicU64, grab: &dyn Fn(ScreenRectangle) -> Result<ImagePixels, GrabFailure>) -> CaptureOutcome {
    match request {
        CaptureRequest::Grab(asked) => {
            CaptureOutcome::Grabbed(GrabOutcome { serial: asked.serial, frames: asked.screens.into_iter().map(grab).collect() })
        }
        CaptureRequest::Boxes(boxes) => {
            let mut indexes = Vec::with_capacity(boxes.frames.len());
            for frame in &boxes.frames {
                if on_show.load(Ordering::SeqCst) != boxes.serial {
                    return CaptureOutcome::Boxes { serial: boxes.serial, indexes: Vec::new() };
                }
                indexes.push(BoxIndex::new(frame));
            }
            CaptureOutcome::Boxes { serial: boxes.serial, indexes }
        }
    }
}

impl CaptureWorker {
    /// Start the worker; each answer wakes the UI thread through `poster`.
    pub(super) fn spawn(poster: WorkerPoster) -> Result<CaptureWorker, WorkerSpawnError> {
        let notify = move || {
            if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                eprintln!("hexway: the frozen screens could not be handed over: {error}");
            }
        };
        CaptureWorker::spawn_with(notify, grab_screen)
    }

    /// Start the worker, grabbing with `grab` and calling `notify` after
    /// each answer.
    fn spawn_with(
        notify: impl Fn() + Send + 'static,
        grab: impl Fn(ScreenRectangle) -> Result<ImagePixels, GrabFailure> + Send + 'static,
    ) -> Result<CaptureWorker, WorkerSpawnError> {
        let (outcomes, on_show) = (outcome_queue(), Arc::new(AtomicU64::new(0)));
        let shown = Arc::clone(&on_show);
        let answer = move |request: CaptureRequest, _: &AtomicBool| serve(request, &shown, &grab);
        let worker = RequestWorker::spawn("capture", ServeOrder::InOrderPromptly, Arc::clone(&outcomes), notify, answer)?;
        Ok(CaptureWorker { worker, outcomes, on_show })
    }

    /// Ask for a grab. Returns false when the worker has stopped.
    pub(super) fn request(&self, request: GrabRequest) -> bool {
        self.worker.request(CaptureRequest::Grab(request))
    }

    /// Ask for the visual boxes of frames on show; any asked for earlier
    /// frames are no longer read. Returns false when the worker has stopped.
    pub(super) fn request_boxes(&self, request: BoxRequest) -> bool {
        self.on_show.store(request.serial, Ordering::SeqCst);
        self.worker.request(CaptureRequest::Boxes(request))
    }

    /// No frames are on show: no boxes asked for are read any more.
    pub(super) fn drop_boxes(&self) {
        self.on_show.store(0, Ordering::SeqCst);
    }

    /// The grabs and boxes answered since the last look.
    pub(super) fn answered(&self) -> Vec<CaptureOutcome> {
        take_outcomes(&self.outcomes)
    }

    /// Ask the worker to stop, without waiting; boxes under way are read no
    /// further.
    pub(super) fn signal_stop(&self) {
        self.drop_boxes();
        self.worker.signal_stop();
    }

    /// Wait for the worker until `deadline`; a grab still under way then is
    /// left to the process exit.
    pub(super) fn finish_by(&mut self, deadline: Instant) {
        self.worker.finish_by(deadline);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BoxRequest, CaptureOutcome, CaptureRequest, CaptureWorker, GRAB_DEADLINE, GrabRequest, GrabTicket, serve};
    use crate::platform::{GrabFailure, ImagePixels, ScreenRectangle};
    use crate::screen_tools::{Frame, VirtualPoint};
    use std::sync::atomic::AtomicU64;
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    /// A screen of `width` by `height` pixels of grain, slow to read boxes from.
    fn grain(width: u32, height: u32) -> Frame<ImagePixels> {
        let mut seed: u32 = 7;
        let mut bytes = Vec::with_capacity(width as usize * height as usize * 4);
        for _ in 0..width * height {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let grey = (seed >> 24) as u8;
            bytes.extend_from_slice(&[grey, grey, grey, 255]);
        }
        let pixels = ImagePixels::new(width, height, bytes).expect("whole");
        Frame::new(VirtualPoint { x: 0, y: 0 }, width, height, 96, pixels).expect("a whole frame")
    }

    fn fake_grab(_: ScreenRectangle) -> Result<ImagePixels, GrabFailure> {
        Ok(ImagePixels::new(1, 1, vec![0; 4]).expect("whole"))
    }

    fn read(outcome: CaptureOutcome) -> Option<(u64, usize)> {
        match outcome {
            CaptureOutcome::Boxes { serial, indexes } => Some((serial, indexes.len())),
            CaptureOutcome::Grabbed(_) => None,
        }
    }

    #[test]
    fn boxes_are_read_only_for_the_frames_on_show() {
        let on_show = AtomicU64::new(3);
        let asked = |serial| CaptureRequest::Boxes(BoxRequest { serial, frames: vec![grain(64, 48), grain(64, 48)] });
        assert_eq!(read(serve(asked(3), &on_show, &fake_grab)), Some((3, 2)), "one per frame");
        assert_eq!(read(serve(asked(2), &on_show, &fake_grab)), Some((2, 0)), "frames since replaced: none read");
    }

    #[test]
    fn a_stale_box_job_is_skipped_and_the_grab_behind_it_is_served_at_once() {
        let (signal, signals) = channel::<()>();
        let notify = move || {
            let _ = signal.send(());
        };
        let worker = CaptureWorker::spawn_with(notify, fake_grab).expect("the worker starts");
        let frames = vec![grain(3840, 2160)];
        let started = Instant::now();
        // Asked for frames no longer on show: nothing is on show.
        assert!(worker.worker.request(CaptureRequest::Boxes(BoxRequest { serial: 4, frames })));
        let screens = vec![ScreenRectangle { left: 0, top: 0, right: 1, bottom: 1 }];
        assert!(worker.request(GrabRequest { serial: 5, screens }));
        for _ in 0..2 {
            signals.recv_timeout(Duration::from_secs(10)).expect("answered");
        }
        assert!(started.elapsed() < Duration::from_millis(500), "no box was read: {:?}", started.elapsed());
        let answered: Vec<Option<(u64, usize)>> = worker.answered().into_iter().map(read).collect();
        assert_eq!(answered, [Some((4, 0)), None], "the stale job, then the grab");
    }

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
