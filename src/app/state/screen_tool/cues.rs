//! The short-lived cues of an open session, each a deadline: the accent the
//! screen's frame wears for a moment after a new freeze, the accent the
//! loupe's ring wears after a pick that keeps the session open, and the
//! close, whose chrome fades over the frozen frame before the session ends.
//! With animations off no accent shows at all. One more deadline rides the
//! same timer: the pointer at rest, which each move pushes back. The module
//! is pure: the host asks when the next cue ends and settles what has.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::render::MotionScale;
use crate::screen_tools::CloseReason;

/// How long the frame and the ring wear the accent.
pub(super) const FRAME_FLASH: Duration = Duration::from_millis(300);
pub(super) const RING_PULSE: Duration = Duration::from_millis(300);
/// How long the pointer stays still before it is at rest.
pub(super) const POINTER_REST: Duration = Duration::from_millis(80);

/// A session's cues.
#[derive(Debug, Default)]
pub(super) struct Cues {
    closing: Option<(CloseReason, Instant)>,
    /// The overlays let every click through while the close fades.
    through: bool,
    frame_until: Option<Instant>,
    ring_until: Option<Instant>,
    rest_at: Option<Instant>,
}

/// What ending cues leave for the host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Settled {
    /// The close whose fade has run.
    pub(super) close: Option<CloseReason>,
    /// An accent ended: the overlays draw again.
    pub(super) repaint: bool,
    /// The pointer came to rest.
    pub(super) rested: bool,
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

    /// The overlays let every click through until the session ends, so a
    /// press is the screen's and never the close's.
    pub(super) fn let_through(&mut self) {
        self.through = true;
    }

    pub(super) fn through(&self) -> bool {
        self.through
    }

    /// The pointer moved at `now`: it is at rest once it stays still for
    /// `POINTER_REST`. Returns whether no rest was awaited, so the timer
    /// must be armed; one awaited is pushed back and the timer, waking at the
    /// old deadline, waits again.
    pub(super) fn rest_from(&mut self, now: Instant) -> bool {
        self.rest_at.replace(now + POINTER_REST).is_none()
    }

    /// Let go of the accents and the rest awaited now, for a timer that
    /// could not be started.
    pub(super) fn clear_accents(&mut self) {
        self.frame_until = None;
        self.ring_until = None;
        self.rest_at = None;
    }

    /// How long until the next cue ends, at least a millisecond. A cue
    /// already due wakes at once: `settle` lets go of each that ended, so a
    /// fade that ran out between a settle and this look still ends the
    /// session instead of stopping the timer.
    pub(super) fn next_wake(&self, now: Instant) -> Option<Duration> {
        let ends = [self.closing.map(|(_, until)| until), self.frame_until, self.ring_until, self.rest_at];
        let soonest = ends.into_iter().flatten().min()?;
        Some(soonest.saturating_duration_since(now).max(Duration::from_millis(1)))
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
        settled.rested = self.rest_at.take_if(|at| *at <= now).is_some();
        settled
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Cues, FRAME_FLASH, POINTER_REST, RING_PULSE, Settled};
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
        assert_eq!(settled, Settled { close: None, repaint: true, rested: false });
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
    fn a_moving_pointer_comes_to_rest_only_once_it_stays_still() {
        let start = Instant::now();
        let mut cues = Cues::default();
        assert!(cues.rest_from(start), "the first move arms the timer");
        assert_eq!(cues.next_wake(start), Some(POINTER_REST));
        for milliseconds in [30, 60] {
            assert!(!cues.rest_from(after(start, milliseconds)), "a move while awaiting arms nothing more");
        }
        let early = cues.settle(start + POINTER_REST);
        assert!(!early.rested && !early.repaint, "still moving 60 ms in: no question yet");
        assert_eq!(cues.next_wake(start + POINTER_REST), Some(Duration::from_millis(60)), "the timer waits again");
        assert!(cues.settle(after(start, 140)).rested, "80 ms after the last move");
        assert!(!cues.settle(after(start, 200)).rested, "once");
        assert_eq!(cues.next_wake(after(start, 200)), None);
        assert!(cues.rest_from(after(start, 300)), "the next move awaits a new rest");
    }

    #[test]
    fn the_next_wake_is_the_soonest_end_of_the_cues_under_way() {
        let start = Instant::now();
        let mut cues = Cues::default();
        cues.flash_frame(start, MotionScale::Full);
        cues.begin_close(CloseReason::Finished, after(start, 100), Duration::from_millis(120));
        assert_eq!(cues.next_wake(after(start, 100)), Some(Duration::from_millis(120)));
    }

    #[test]
    fn a_fade_that_ran_out_before_the_timer_is_armed_wakes_it_at_once_and_never_stops_it() {
        let start = Instant::now();
        let mut cues = Cues::default();
        cues.begin_close(CloseReason::Finished, start, Duration::from_millis(120));
        assert_eq!(cues.settle(after(start, 119)).close, None, "the timer woke a moment early");
        assert_eq!(cues.next_wake(after(start, 121)), Some(Duration::from_millis(1)), "due by the time it is armed again");
        assert_eq!(cues.settle(after(start, 122)).close, Some(CloseReason::Finished));
    }

    #[test]
    fn letting_clicks_through_holds_until_the_session_ends_and_a_plain_close_takes_them() {
        let start = Instant::now();
        let mut plain = Cues::default();
        plain.begin_close(CloseReason::Finished, start, Duration::from_millis(120));
        assert!(!plain.through(), "a copy's close still takes a press");
        let mut through = Cues::default();
        through.let_through();
        through.begin_close(CloseReason::Finished, start, Duration::from_millis(120));
        assert!(through.through() && through.closing() == Some(CloseReason::Finished));
    }
}
