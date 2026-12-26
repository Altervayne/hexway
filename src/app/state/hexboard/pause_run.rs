//! How long recording stays paused. A timed pause names its moment by the
//! wall clock, which is all a run of Hexway after this one has; within a run
//! its length is timed too, so a clock set ahead ends no pause early.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::history_clock::Moment;
use super::watch_host::HexboardSide;
use crate::config::Pause;
use crate::ui::BoardPaused;

/// How far apart the two clocks may be before the pause's end is said as the
/// wall clock will show it.
const DRIFT_MS: u64 = 2_000;

/// A timed pause as this run times it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TimedPause {
    /// The moment it names, in UTC milliseconds since 1970.
    until: u64,
    /// When its length is over.
    over: Instant,
}

impl HexboardSide {
    /// Whether recording is paused at `at`. It is until the pause was read.
    pub(super) fn is_paused(&self, at: Moment) -> bool {
        match self.pause {
            None | Some(Pause::On) => true,
            Some(Pause::Off) => false,
            Some(Pause::Until(until)) => at.utc < until || self.time_left(at) > Duration::ZERO,
        }
    }

    /// The pause as the panel says it, `None` when recording is not paused.
    pub(super) fn paused_words(&self, at: Moment) -> Option<BoardPaused> {
        match self.pause? {
            Pause::Off => None,
            Pause::On => Some(BoardPaused::UntilResumed),
            Pause::Until(until) => self.is_paused(at).then(|| {
                let over = at.utc.saturating_add(self.time_left(at).as_millis() as u64);
                BoardPaused::Until(if over > until.saturating_add(DRIFT_MS) { over } else { until })
            }),
        }
    }

    /// The time left of the pause as this run times it.
    fn time_left(&self, at: Moment) -> Duration {
        let timed = self.timed_pause.filter(|timed| self.pause == Some(Pause::Until(timed.until)));
        timed.map_or(Duration::ZERO, |timed| timed.over.saturating_duration_since(at.run))
    }

    /// Take the pause the file holds. One that could not be saved there still
    /// holds when it is the stricter.
    pub(super) fn take_read_pause(&mut self, read: Pause, at: Moment) {
        self.follow_pause(self.unsaved_pause.map_or(read, |unsaved| unsaved.stricter(read)), at);
    }

    /// Pause as asked though the file could not be written. `Pause::Off` lets
    /// an earlier one go, as a save that worked does.
    pub(super) fn hold_unsaved_pause(&mut self, pause: Pause, at: Moment) {
        self.unsaved_pause = Some(pause);
        self.follow_pause(pause, at);
    }

    /// `pause` is in force. A timed one is timed from the first look at it.
    fn follow_pause(&mut self, pause: Pause, at: Moment) {
        self.pause = Some(pause);
        if let Pause::Until(until) = pause {
            if self.timed_pause.is_none_or(|timed| timed.until != until) {
                let over = at.run.checked_add(Duration::from_millis(until.saturating_sub(at.utc)));
                self.timed_pause = over.map(|over| TimedPause { until, over });
            }
        }
    }

    /// A timed pause ran out by `at`. Returns whether one did.
    pub(super) fn end_pause(&mut self, at: Moment) -> bool {
        let ran_out = matches!(self.pause, Some(Pause::Until(_))) && !self.is_paused(at);
        if ran_out {
            self.pause = Some(Pause::Off);
        }
        ran_out
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BoardPaused, HexboardSide, Moment, Pause};
    use std::time::{Duration, Instant};

    const MINUTE: u64 = 60_000;
    const NOON: u64 = 1_797_940_800_000;

    /// `minutes` into the run, on a wall clock `ahead` minutes fast.
    fn after(start: Instant, minutes: u64, ahead: u64) -> Moment {
        Moment { utc: NOON + (minutes + ahead) * MINUTE, run: start + Duration::from_secs(minutes * 60) }
    }

    #[test]
    fn a_pause_the_file_does_not_hold_stays_when_it_is_the_stricter_and_a_read_one_is_replaced() {
        let mut side = HexboardSide::default();
        let now = Moment { utc: 0, run: Instant::now() };
        side.take_read_pause(Pause::On, now);
        side.take_read_pause(Pause::Off, now);
        assert_eq!(side.pause, Some(Pause::Off), "resumed by hand");
        side.hold_unsaved_pause(Pause::Until(10), now);
        for (read, holds) in [
            (Pause::Off, Pause::Until(10)),
            (Pause::Until(4), Pause::Until(10)),
            (Pause::Until(20), Pause::Until(20)),
            (Pause::On, Pause::On),
        ] {
            side.take_read_pause(read, now);
            assert_eq!(side.pause, Some(holds), "{read:?}");
        }
        side.hold_unsaved_pause(Pause::Off, now);
        side.take_read_pause(Pause::Until(4), now);
        assert_eq!(side.pause, Some(Pause::Until(4)));
    }

    #[test]
    fn a_timed_pause_ends_at_its_moment_and_an_open_one_never() {
        let (mut side, start) = (HexboardSide::default(), Instant::now());
        assert!(side.is_paused(after(start, 0, 0)), "until it was read");
        side.take_read_pause(Pause::Until(NOON + 30 * MINUTE), after(start, 0, 0));
        assert!(side.is_paused(after(start, 29, 0)) && !side.end_pause(after(start, 29, 0)));
        assert_eq!(side.paused_words(after(start, 29, 0)), Some(BoardPaused::Until(NOON + 30 * MINUTE)));
        assert!(side.end_pause(after(start, 30, 0)));
        assert_eq!((side.pause, side.paused_words(after(start, 30, 0))), (Some(Pause::Off), None));
        side.take_read_pause(Pause::On, after(start, 30, 0));
        assert!(!side.end_pause(after(start, 30 * 24 * 365, 0)));
    }

    #[test]
    fn a_clock_set_ahead_ends_no_pause_early_and_its_end_is_said_by_the_new_clock() {
        let (mut side, start) = (HexboardSide::default(), Instant::now());
        let until = Pause::Until(NOON + 30 * MINUTE);
        side.take_read_pause(until, after(start, 0, 0));
        let jumped = after(start, 10, 180);
        side.take_read_pause(until, jumped);
        assert!(side.is_paused(jumped) && !side.end_pause(jumped), "read again, it is the same pause");
        assert_eq!(side.paused_words(jumped), Some(BoardPaused::Until(NOON + 210 * MINUTE)));
        assert!(!side.end_pause(after(start, 29, 180)) && side.end_pause(after(start, 30, 180)));

        let mut next = HexboardSide::default();
        next.take_read_pause(until, jumped);
        assert!(!next.is_paused(jumped), "the next run has the wall clock alone");
    }

    #[test]
    fn a_moment_past_every_clock_pauses_without_a_length() {
        let (mut side, start) = (HexboardSide::default(), Instant::now());
        side.take_read_pause(Pause::Until(u64::MAX), after(start, 0, 0));
        assert!(side.is_paused(after(start, 600, 0)));
        assert_eq!(side.paused_words(after(start, 600, 0)), Some(BoardPaused::Until(u64::MAX)));
    }
}
