//! A recording's constant timeline: 30 frames a second on a fixed grid of
//! ticks, so a file never has a variable frame rate, which editors trip on.
//! Ticks are counted from the clock's start, and the file's time starts at
//! the tick of the first frame. A tick with no new frame repeats the last
//! one; a tick missed because writing held the thread is skipped. Each sample
//! is held until the next one's time is known and written then, with a
//! length reaching that time, so the sample before skipped ticks covers
//! them; the last one held is written at the end, one tick long. Ticks that
//! pass while paused move the first frame's tick along, so a pause leaves
//! no gap in the file. Every time
//! is worked out from its tick number, never by adding periods, so the grid
//! never drifts. Times are in 100-nanosecond units, as Media Foundation
//! stamps samples.

// -- Std Imports --
use std::time::Duration;

/// The frame rate every recording is encoded at.
pub const FRAMES_PER_SECOND: u32 = 30;

/// Sample time units in a second.
const UNITS_PER_SECOND: u64 = 10_000_000;

const NANOSECONDS_PER_SECOND: u128 = 1_000_000_000;

/// The time of `tick`, in 100-nanosecond units, rounded down.
pub fn tick_time(tick: u64) -> i64 {
    (u128::from(tick) * u128::from(UNITS_PER_SECOND) / u128::from(FRAMES_PER_SECOND)) as i64
}

/// How long after the clock's start `tick` is due, rounded up to the
/// nanosecond, so a wake at that moment always finds the tick come.
pub fn tick_due(tick: u64) -> Duration {
    let rate = u128::from(FRAMES_PER_SECOND);
    let nanoseconds = (u128::from(tick) * NANOSECONDS_PER_SECOND).div_ceil(rate);
    Duration::from_nanos(nanoseconds as u64)
}

/// The latest tick whose time has come `elapsed` after the clock's start.
pub fn tick_at(elapsed: Duration) -> u64 {
    (elapsed.as_nanos() * u128::from(FRAMES_PER_SECOND) / NANOSECONDS_PER_SECOND) as u64
}

/// What a sample shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleFrame {
    /// A frame that arrived since the last tick.
    New,
    /// The last frame again: the screen did not change.
    Repeat,
}

/// One sample to hold, at its time in 100-nanosecond units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimedSample {
    pub time: i64,
    pub frame: SampleFrame,
    /// The ticks missed since the last sample, which nothing is written for.
    pub skipped: u64,
    /// The final length of the sample held before this one, to write it
    /// with now; none for the first.
    pub previous_length: Option<i64>,
}

/// Where a recording is on its grid of ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecordTimeline {
    /// The tick of the first frame; none until one arrives.
    first: Option<u64>,
    /// The tick after the last one handled.
    next: u64,
    /// The index from the first frame of the sample held now.
    held: Option<u64>,
}

impl RecordTimeline {
    pub fn new() -> RecordTimeline {
        RecordTimeline::default()
    }

    /// How long after the clock's start the next tick is due.
    pub fn next_due(&self) -> Duration {
        tick_due(self.next)
    }

    /// The sample to hold `elapsed` after the clock's start, `new_frame`
    /// saying whether a frame arrived since the last tick, with the length to
    /// write the one held before it with. None before the first frame, and
    /// for a wake before the next tick is due.
    pub fn on_tick(&mut self, elapsed: Duration, new_frame: bool) -> Option<TimedSample> {
        let current = tick_at(elapsed);
        if current < self.next {
            return None;
        }
        let missed = current - self.next;
        self.next = current + 1;
        let (first, skipped) = match self.first {
            Some(first) => (first, missed),
            None if new_frame => {
                self.first = Some(current);
                (current, 0)
            }
            None => return None,
        };
        let index = current - first;
        let previous_length = self.held.replace(index).map(|held| tick_time(index) - tick_time(held));
        Some(TimedSample {
            time: tick_time(index),
            frame: if new_frame { SampleFrame::New } else { SampleFrame::Repeat },
            skipped,
            previous_length,
        })
    }

    /// A wake `elapsed` after the clock's start while the recording is
    /// paused: the ticks that came pass with nothing written, and the file's
    /// time moves on from where the pause began, so the pause leaves no gap.
    pub fn pass(&mut self, elapsed: Duration) {
        let current = tick_at(elapsed);
        if current < self.next {
            return;
        }
        let passed = current + 1 - self.next;
        self.next = current + 1;
        if let Some(first) = self.first.as_mut() {
            *first += passed;
        }
    }

    /// The length the sample held last is written with at the end: one tick.
    /// None when nothing is held.
    pub fn closing_length(&self) -> Option<i64> {
        self.held.map(|held| tick_time(held + 1) - tick_time(held))
    }

    /// The clock time the file's time starts from, in 100-nanosecond units:
    /// the first frame's tick, moved along by each pause. None before the
    /// first frame.
    pub fn origin(&self) -> Option<i64> {
        self.first.map(tick_time)
    }

    /// The clock time, in 100-nanosecond units, the ticks handled reach: the
    /// next tick's.
    pub fn reach(&self) -> i64 {
        tick_time(self.next)
    }

    /// Whether a sample has been written.
    #[cfg(test)]
    pub fn has_started(&self) -> bool {
        self.first.is_some()
    }

    /// How long the written samples last, from the first frame to the end of
    /// the last tick handled.
    pub fn covered(&self) -> Duration {
        match self.first {
            Some(first) => tick_due(self.next - first),
            None => Duration::ZERO,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FRAMES_PER_SECOND, RecordTimeline, SampleFrame, tick_at, tick_due, tick_time};
    use std::time::Duration;

    #[test]
    fn the_grid_is_exact_at_every_second_and_never_drifts() {
        assert_eq!(tick_time(0), 0);
        assert_eq!(tick_time(1), 333_333);
        assert_eq!(tick_time(2), 666_666);
        assert_eq!(tick_time(30), 10_000_000);
        let hour = u64::from(FRAMES_PER_SECOND) * 3600;
        assert_eq!(tick_time(hour), 36_000_000_000, "an hour of ticks is an hour");
        assert_eq!(tick_due(30), Duration::from_secs(1));
        assert_eq!(tick_at(Duration::from_secs(1)), 30);
        for tick in [1, 2, 7, 29, 31, 1000, hour + 1] {
            assert_eq!(tick_at(tick_due(tick)), tick, "a wake when a tick is due finds it come");
            assert_eq!(tick_at(tick_due(tick) - Duration::from_nanos(1)), tick - 1);
        }
    }

    #[test]
    fn nothing_is_written_before_the_first_frame_and_its_tick_is_time_zero() {
        let mut timeline = RecordTimeline::new();
        assert_eq!(timeline.on_tick(tick_due(0), false), None);
        assert_eq!(timeline.on_tick(tick_due(1), false), None);
        assert!(!timeline.has_started());
        assert_eq!(timeline.covered(), Duration::ZERO);
        assert_eq!(timeline.closing_length(), None, "nothing held");
        let first = timeline.on_tick(tick_due(5), true).expect("the first frame is written");
        assert_eq!((first.time, first.frame, first.skipped, first.previous_length), (0, SampleFrame::New, 0, None));
        assert!(timeline.has_started());
        assert_eq!(timeline.closing_length(), Some(333_333));
        assert_eq!(timeline.next_due(), tick_due(6));
    }

    #[test]
    fn a_tick_without_a_new_frame_repeats_the_last_one_and_each_sample_lasts_to_the_next() {
        let mut timeline = RecordTimeline::new();
        timeline.on_tick(tick_due(0), true).expect("written");
        let repeat = timeline.on_tick(tick_due(1), false).expect("repeated");
        assert_eq!((repeat.time, repeat.frame, repeat.skipped), (333_333, SampleFrame::Repeat, 0));
        assert_eq!(repeat.previous_length, Some(333_333));
        let next = timeline.on_tick(tick_due(2), true).expect("written");
        assert_eq!((next.time, next.frame, next.previous_length), (666_666, SampleFrame::New, Some(333_333)));
        assert_eq!(timeline.closing_length(), Some(333_334), "the last one lasts its own tick");
    }

    #[test]
    fn missed_ticks_are_skipped_and_the_sample_before_them_is_lengthened_to_cover_them() {
        let mut timeline = RecordTimeline::new();
        timeline.on_tick(tick_due(10), true).expect("written");
        let late = timeline.on_tick(tick_due(14) + Duration::from_millis(5), true).expect("written");
        assert_eq!((late.time, late.skipped), (tick_time(4), 3));
        assert_eq!(late.previous_length, Some(tick_time(4)), "four ticks: its own and the three skipped");
        assert_eq!(timeline.covered(), tick_due(5));
        assert_eq!(timeline.next_due(), tick_due(15));
    }

    #[test]
    fn an_early_wake_writes_nothing_and_changes_nothing() {
        let mut timeline = RecordTimeline::new();
        timeline.on_tick(tick_due(3), true).expect("written");
        let before = timeline;
        assert_eq!(timeline.on_tick(tick_due(4) - Duration::from_nanos(1), true), None);
        assert_eq!(timeline, before);
    }

    #[test]
    fn a_pause_writes_nothing_and_the_file_s_time_goes_on_from_where_it_began() {
        let mut timeline = RecordTimeline::new();
        timeline.on_tick(tick_due(0), true).expect("written");
        timeline.on_tick(tick_due(1), true).expect("written");
        for tick in 2..=31 {
            timeline.pass(tick_due(tick));
        }
        assert_eq!(timeline.covered(), tick_due(2), "the paused second is left out");
        let resumed = timeline.on_tick(tick_due(32), true).expect("written");
        assert_eq!((resumed.time, resumed.skipped), (tick_time(2), 0));
        assert_eq!(resumed.previous_length, Some(tick_time(2) - tick_time(1)), "the frame before the pause lasts a tick");
        assert_eq!(timeline.covered(), tick_due(3));
    }

    #[test]
    fn the_origin_is_the_first_frame_s_tick_and_a_pause_moves_it_by_the_ticks_it_passed() {
        let mut timeline = RecordTimeline::new();
        timeline.on_tick(tick_due(4), false);
        assert_eq!(timeline.origin(), None, "no frame yet");
        timeline.on_tick(tick_due(5), true).expect("written");
        assert_eq!((timeline.origin(), timeline.reach()), (Some(tick_time(5)), tick_time(6)));
        timeline.on_tick(tick_due(9), true).expect("written");
        assert_eq!(timeline.origin(), Some(tick_time(5)), "skipped ticks are in the file");
        for tick in 10..=14 {
            timeline.pass(tick_due(tick));
        }
        assert_eq!((timeline.origin(), timeline.reach()), (Some(tick_time(10)), tick_time(15)));
    }

    #[test]
    fn the_covered_length_ends_at_the_last_tick_handled() {
        let mut timeline = RecordTimeline::new();
        timeline.on_tick(tick_due(2), true).expect("written");
        for tick in 3..=61 {
            timeline.on_tick(tick_due(tick), tick % 2 == 0).expect("written");
        }
        assert_eq!(timeline.covered(), Duration::from_secs(2));
    }
}
