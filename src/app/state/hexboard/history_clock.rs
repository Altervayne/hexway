//! Whether the PC's clock can be trusted, so that a wrong one removes nothing
//! for its age. A clock more than a day past the last time seen is either time
//! away or a clock set wrong, and one more than a day behind it was set wrong
//! then or is now. Either is trusted once Hexway has run long enough with the
//! clock still there, added up over its runs: an hour for time away shorter
//! than the age limit, a day for the rest. A clock back from such a move is
//! trusted at once.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::config::{ClockMarks, ClockMove, Contents};

const HOUR_MS: u64 = 60 * 60 * 1000;
const DAY_MS: u64 = 24 * HOUR_MS;
/// Between two runs, a moved clock is the same one up to this far on.
const MOST_AWAY: u64 = 30 * DAY_MS;

/// One moment, on the PC's clock and on one nobody sets.
#[derive(Clone, Copy, Debug)]
pub(super) struct Moment {
    /// UTC milliseconds since 1970.
    pub(super) utc: u64,
    pub(super) run: Instant,
}

impl Moment {
    fn ran_until(self, later: Moment) -> u64 {
        u64::try_from(later.run.saturating_duration_since(self.run).as_millis()).unwrap_or(u64::MAX)
    }

    /// What the clock should show at `later`, had it run on from here.
    fn expected(self, later: Moment) -> u64 {
        self.utc.saturating_add(self.ran_until(later))
    }
}

pub(super) struct HistoryClock {
    marks: ClockMarks,
    /// When the clock was last trusted in this run.
    trusted: Option<Moment>,
    /// The last look in this run.
    last: Option<Moment>,
}

impl HistoryClock {
    /// The clock at `at`, from the marks of the store of `contents`. With none,
    /// the time now is the last one seen.
    pub(super) fn of(contents: &Contents, at: Moment) -> HistoryClock {
        let first = ClockMarks { seen: at.utc, before: None, right_for: 0, moved: None };
        let mut clock = HistoryClock { marks: contents.clock.unwrap_or(first), trusted: None, last: None };
        clock.note(at);
        clock
    }

    pub(super) fn marks(&self) -> ClockMarks {
        self.marks
    }

    pub(super) fn is_right(&self) -> bool {
        self.marks.moved.is_none()
    }

    /// Whether running time counts towards trusting the clock, or towards
    /// forgetting its last move, and is written even when nothing else is.
    pub(super) fn is_counting(&self) -> bool {
        self.marks.moved.is_some() || self.marks.before.is_some()
    }

    /// Take in the clock at `at`, with items kept for `max_age_days`, 0 for
    /// ever. Returns whether it is trusted.
    pub(super) fn look(&mut self, at: Moment, max_age_days: u32) -> bool {
        self.note(at);
        let Some(ClockMove { ran, .. }) = self.marks.moved else {
            return true;
        };
        let expected = self.expected(at);
        let ahead = at.utc.checked_sub(expected);
        let age = u64::from(max_age_days) * DAY_MS;
        let away = ahead.is_some_and(|ahead| age == 0 || ahead < age);
        if ran < if away { HOUR_MS } else { DAY_MS } {
            return false;
        }
        self.trust(at, ahead.map(|_| expected), 0);
        true
    }

    /// Take in the clock at `at`, adding the time run since the last look.
    pub(super) fn note(&mut self, at: Moment) {
        let ClockMarks { seen, before, right_for, moved } = self.marks;
        let ran = self.last.map_or(0, |last| last.ran_until(at));
        let ahead = at.utc > self.expected(at).saturating_add(DAY_MS);
        let behind = at.utc.saturating_add(DAY_MS) < seen;
        let returned = behind && before.is_some_and(|before| at.utc.saturating_add(DAY_MS) >= before);
        if ahead || behind && !returned {
            let still = moved.filter(|moved| match self.last {
                Some(last) => at.utc.abs_diff(last.expected(at)) <= DAY_MS,
                None => (moved.at.saturating_sub(DAY_MS)..=moved.at.saturating_add(MOST_AWAY)).contains(&at.utc),
            });
            let ran = still.map_or(0, |moved| moved.ran.saturating_add(ran));
            self.marks.moved = Some(ClockMove { at: at.utc, ran });
        } else {
            let right_for = if moved.is_none() { right_for.saturating_add(ran) } else { right_for };
            // Past a day, a clock set back is one more move, not a return.
            let before = before.filter(|_| !returned && right_for < DAY_MS);
            self.trust(at, before, if before.is_some() { right_for } else { 0 });
        }
        self.last = Some(at);
    }

    /// What the clock should show at `at`, as far as is known.
    fn expected(&self, at: Moment) -> u64 {
        self.trusted.map_or(self.marks.seen, |trusted| trusted.expected(at))
    }

    fn trust(&mut self, at: Moment, before: Option<u64>, right_for: u64) {
        self.marks = ClockMarks { seen: at.utc, before, right_for, moved: None };
        self.trusted = Some(at);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DAY_MS, HistoryClock, Moment};
    use crate::app::state::hexboard::test_captures::store;
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{ClockMarks, StoreCondition};
    use std::time::{Duration, Instant};

    const SEEN: u64 = 1000 * DAY_MS;
    const MINUTE: u64 = 60 * 1000;
    const HOUR: i64 = 60;
    const DAY: i64 = 24 * HOUR;
    const MONTH: u32 = 30;

    const STILL: ClockMarks = ClockMarks { seen: SEEN, before: None, right_for: 0, moved: None };

    /// One run from `marks` over `looks`: the minutes run, then what the clock
    /// shows past or before `SEEN`, in minutes. The answers, and the marks left.
    fn run(marks: ClockMarks, looks: &[(u64, i64)]) -> (Vec<bool>, ClockMarks) {
        let start = Instant::now();
        let mut clock = HistoryClock { marks, trusted: None, last: None };
        let mut look = |(ran, shows): &(u64, i64)| {
            let utc = SEEN.saturating_add_signed(shows * MINUTE as i64);
            clock.look(Moment { utc, run: start + Duration::from_secs(ran * 60) }, MONTH)
        };
        let answers = looks.iter().map(&mut look).collect();
        (answers, clock.marks)
    }

    fn trusted(looks: &[(u64, i64)]) -> Vec<bool> {
        run(STILL, looks).0
    }

    #[test]
    fn time_away_is_trusted_after_an_hour_and_past_the_age_limit_after_a_day() {
        assert_eq!(trusted(&[(0, DAY), (1, 2 * DAY)]), [true, true], "a day is no move");
        assert_eq!(trusted(&[(0, 3 * DAY), (59, 3 * DAY + 59), (60, 3 * DAY + 60)]), [false, false, true]);
        assert_eq!(trusted(&[(0, 40 * DAY), (1439, 41 * DAY - 1), (1440, 41 * DAY)]), [false, false, true]);
        // Another move meanwhile starts the hour again.
        let again = [(0, 3 * DAY), (59, 9 * DAY), (61, 9 * DAY), (119, 9 * DAY)];
        assert_eq!(trusted(&again), [false, false, false, true]);
    }

    #[test]
    fn short_runs_add_up_until_the_clock_leaves_where_it_moved_to() {
        let half_an_hour = |marks, day: i64| run(marks, &[(0, day * DAY), (30, day * DAY + 30)]);
        let (first, marks) = half_an_hour(STILL, 3);
        let (second, marks_after) = half_an_hour(marks, 4);
        assert_eq!((first, second), (vec![false, false], vec![false, true]));
        assert_eq!((marks_after.seen, marks_after.moved), (SEEN + 4 * DAY_MS + 30 * MINUTE, None));
        // Two years on is another move, and the days it takes start over.
        let (_, marks) = half_an_hour(marks, 700);
        assert_eq!(marks.moved.map(|moved| moved.ran), Some(30 * MINUTE));
        assert_eq!(half_an_hour(marks, 0).1.moved, None, "back where it was");
    }

    #[test]
    fn days_that_the_run_itself_lasted_are_no_move() {
        let days = 5 * DAY;
        assert_eq!(trusted(&[(0, 0), (days as u64, days)]), [true, true]);
        assert_eq!(trusted(&[(0, 0), (1, days)]), [true, false]);
    }

    #[test]
    fn a_clock_back_from_a_move_is_right_at_once_until_that_move_was_right_for_a_day() {
        assert_eq!(trusted(&[(0, 0), (1, 10 * DAY), (2, 2)]), [true, false, true], "not trusted yet");
        let there = [(0, 0), (1, 10 * DAY), (61, 10 * DAY + 60)];
        let (answers, marks) = run(STILL, &there);
        assert_eq!((answers, marks.before), (vec![true, false, true], Some(SEEN + 61 * MINUTE)));
        assert_eq!(run(marks, &[(0, DAY)]).0, [true]);
        let (_, half) = run(marks, &[(0, 10 * DAY + 60), (720, 10 * DAY + 780)]);
        assert!(half.before.is_some());
        let (_, whole) = run(half, &[(0, 10 * DAY + 780), (720, 11 * DAY + 60)]);
        assert_eq!((whole.before, whole.right_for), (None, 0), "a day over two runs");
        assert_eq!(run(whole, &[(0, DAY)]).0, [false]);
    }

    #[test]
    fn a_clock_behind_the_last_time_seen_is_trusted_after_a_day_there() {
        let years = -900 * DAY;
        assert_eq!(trusted(&[(0, years), (1439, years + 1439), (1440, years + 1440)]), [false, false, true]);
        assert_eq!(trusted(&[(0, years), (100, years), (101, 1)]), [false, false, true], "or once it caught up");
    }

    #[test]
    fn with_no_marks_the_time_now_is_the_last_one_seen() {
        let scratch = ScratchDirectory::new("clock_no_marks");
        let contents = store(&scratch.path.join("store")).load(SEEN);
        assert_eq!((contents.condition, contents.clock), (StoreCondition::Empty, None));
        let at = Moment { utc: SEEN, run: Instant::now() };
        assert_eq!(HistoryClock::of(&contents, at).marks(), STILL);
    }
}
