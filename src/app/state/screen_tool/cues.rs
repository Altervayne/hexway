//! The short-lived cues of an open session, each a deadline: the accent the
//! screen's frame wears for a moment after a new freeze, the accent the
//! loupe's ring wears after a pick that keeps the session open, and the
//! close, whose chrome fades over the frozen frame before the session ends.
//! With animations off no accent shows at all. The module is pure: the host
//! asks when the next cue ends and settles what has.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::render::MotionScale;
use crate::screen_tools::CloseReason;

/// How long the frame and the ring wear the accent.
pub(super) const FRAME_FLASH: Duration = Duration::from_millis(300);
pub(super) const RING_PULSE: Duration = Duration::from_millis(300);

/// A session's cues.
#[derive(Debug, Default)]
pub(super) struct Cues {
    closing: Option<(CloseReason, Instant)>,
    frame_until: Option<Instant>,
    ring_until: Option<Instant>,
}

/// What ending cues leave for the host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Settled {
    /// The close whose fade has run.
    pub(super) close: Option<CloseReason>,
    /// An accent ended: the overlays draw again.
    pub(super) repaint: bool,
}

impl Cues {
    /// A new freeze landed at `now`.
    pub(super) fn flash_frame(&mut self, now: Instant, motion: MotionScale) {
        if motion != MotionScale::Off {
            self.frame_until = Some(now + FRAME_FLASH);
        }
    }

    /// A pick was made at `now` with the session left open.
    pub(super) fn pulse_ring(&mut self, now: Instant, motion: MotionScale) {
        if motion != MotionScale::Off {
            self.ring_until = Some(now + RING_PULSE);
        }
    }

    pub(super) fn frame_lit(&self, now: Instant) -> bool {
        self.frame_until.is_some_and(|until| now < until)
    }

    pub(super) fn ring_lit(&self, now: Instant) -> bool {
        self.ring_until.is_some_and(|until| now < until)
    }

    /// The session closes for `reason` once `fade` has run.
    pub(super) fn begin_close(&mut self, reason: CloseReason, now: Instant, fade: Duration) {
        self.closing.get_or_insert((reason, now + fade));
    }

    /// The reason of a close under way.
    pub(super) fn closing(&self) -> Option<CloseReason> {
        self.closing.map(|(reason, _)| reason)
    }

    /// Let go of the accents now, for a timer that could not be started.
    pub(super) fn clear_accents(&mut self) {
        self.frame_until = None;
        self.ring_until = None;
    }

    /// How long until the next cue ends, at least a millisecond.
    pub(super) fn next_wake(&self, now: Instant) -> Option<Duration> {
        let ends = [self.closing.map(|(_, until)| until), self.frame_until, self.ring_until];
        let soonest = ends.into_iter().flatten().filter(|until| *until > now).min()?;
        Some((soonest - now).max(Duration::from_millis(1)))
    }

    /// Let go of the accents that have ended by `now`, and say what ended.
    pub(super) fn settle(&mut self, now: Instant) -> Settled {
        let mut settled = Settled::default();
        for until in [&mut self.frame_until, &mut self.ring_until] {
            if until.is_some_and(|end| end <= now) {
                *until = None;
                settled.repaint = true;
            }
        }
        settled.close = self.closing.filter(|(_, end)| *end <= now).map(|(reason, _)| reason);
        settled
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Cues, FRAME_FLASH, RING_PULSE, Settled};
    use crate::render::MotionScale;
    use crate::screen_tools::CloseReason;
    use std::time::{Duration, Instant};

    fn after(start: Instant, milliseconds: u64) -> Instant {
        start + Duration::from_millis(milliseconds)
    }

    #[test]
    fn the_frame_wears_the_accent_for_its_flash_and_then_lets_go() {
        let start = Instant::now();
        let mut cues = Cues::default();
        assert!(!cues.frame_lit(start));
        cues.flash_frame(start, MotionScale::Full);
        assert!(cues.frame_lit(after(start, 299)));
        assert!(!cues.frame_lit(start + FRAME_FLASH));
        assert_eq!(cues.next_wake(start), Some(FRAME_FLASH));
        let settled = cues.settle(start + FRAME_FLASH);
        assert_eq!(settled, Settled { close: None, repaint: true });
        assert_eq!(cues.next_wake(start + FRAME_FLASH), None, "nothing left to wait for");
    }

    #[test]
    fn with_animations_off_no_accent_shows_and_reduced_motion_keeps_them() {
        let start = Instant::now();
        let mut cues = Cues::default();
        cues.flash_frame(start, MotionScale::Off);
        cues.pulse_ring(start, MotionScale::Off);
        assert!(!cues.frame_lit(start) && !cues.ring_lit(start));
        assert_eq!(cues.next_wake(start), None);
        cues.pulse_ring(start, MotionScale::Reduced);
        assert!(cues.ring_lit(after(start, 1)));
        assert_eq!(cues.next_wake(start), Some(RING_PULSE));
    }

    #[test]
    fn a_close_waits_out_its_fade_and_a_second_one_does_not_restart_it() {
        let start = Instant::now();
        let mut cues = Cues::default();
        cues.begin_close(CloseReason::Cancelled, start, Duration::from_millis(120));
        cues.begin_close(CloseReason::Finished, after(start, 100), Duration::from_millis(120));
        assert_eq!(cues.closing(), Some(CloseReason::Cancelled));
        assert_eq!(cues.settle(after(start, 119)).close, None);
        assert_eq!(cues.settle(after(start, 120)).close, Some(CloseReason::Cancelled));
    }

    #[test]
    fn the_next_wake_is_the_soonest_end_of_the_cues_under_way() {
        let start = Instant::now();
        let mut cues = Cues::default();
        cues.flash_frame(start, MotionScale::Full);
        cues.begin_close(CloseReason::Finished, after(start, 100), Duration::from_millis(120));
        assert_eq!(cues.next_wake(after(start, 100)), Some(Duration::from_millis(120)));
    }
}
