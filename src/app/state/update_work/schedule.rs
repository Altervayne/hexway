//! When the update worker is asked, and what a silence means. Checks come by
//! themselves only with the switch on, when `check_due` says so; a click asks
//! at once, and makes the check already under way the person's. Plain values:
//! the caller reads the clocks.

// -- Std Imports --
use std::time::{Duration, Instant, SystemTime};

// -- Crate Imports --
use crate::app::update::CHECK_LIMIT;
use crate::config::{CheckRun, check_due, later_holds};

/// The wait before a look at a connection that had no internet, at what it
/// costs, and at a folder that could not be cleared.
const LOOK_AGAIN: Duration = Duration::from_secs(60);

/// A check under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Asked {
    since: Instant,
    by_hand: bool,
}

/// What the worker was asked, and when it is asked next.
#[derive(Debug)]
pub(super) struct Schedule {
    started: Instant,
    run: CheckRun,
    last_success: Option<SystemTime>,
    asked: Option<Asked>,
    /// Not before this: there was no internet.
    not_before: Option<Instant>,
    /// When the person put the version found off.
    later: Option<SystemTime>,
    connection_seen: Option<Instant>,
    clear_tried: Option<Instant>,
    cleared: bool,
}

impl Schedule {
    pub(super) fn starting(started: Instant) -> Schedule {
        Schedule {
            started,
            run: CheckRun::NotChecked,
            last_success: None,
            asked: None,
            not_before: None,
            later: None,
            connection_seen: None,
            clear_tried: None,
            cleared: false,
        }
    }

    pub(super) fn remember(&mut self, last_success: Option<SystemTime>) {
        self.last_success = last_success;
    }

    /// Whether a check goes out by itself now; it then counts as asked.
    pub(super) fn check_by_itself(&mut self, allowed: bool, now: Instant, wall: SystemTime) -> bool {
        let due = allowed
            && self.asked.is_none()
            && self.not_before.is_none_or(|not_before| now >= not_before)
            && check_due(now.duration_since(self.started), self.run, self.last_success, wall);
        if due {
            self.asked = Some(Asked { since: now, by_hand: false });
        }
        due
    }

    /// The person asks: whether the worker is to be asked, or already was.
    pub(super) fn check_by_hand(&mut self, now: Instant) -> bool {
        match &mut self.asked {
            Some(asked) => {
                asked.by_hand = true;
                false
            }
            None => {
                self.asked = Some(Asked { since: now, by_hand: true });
                true
            }
        }
    }

    /// The check under way found no internet, which counts as nothing.
    /// Whether the person waits for it, so it is tried all the same.
    pub(super) fn no_internet(&mut self, now: Instant) -> bool {
        let by_hand = self.asked.take().is_some_and(|asked| asked.by_hand);
        if by_hand {
            return self.check_by_hand(now);
        }
        self.not_before = Some(now + LOOK_AGAIN);
        false
    }

    /// The PC woke, or its network may be back: the wait is over.
    pub(super) fn woke(&mut self) {
        self.not_before = None;
    }

    /// The check under way was answered at `wall`: whether the person had
    /// asked. An answer after the limit still counts.
    pub(super) fn answered(&mut self, wall: SystemTime) -> bool {
        (self.run, self.last_success) = (CheckRun::Succeeded, Some(wall));
        self.asked.take().is_some_and(|asked| asked.by_hand)
    }

    /// The check under way failed at `wall`: whether the person had asked;
    /// `None` when it was given up before.
    pub(super) fn failed(&mut self, wall: SystemTime) -> Option<bool> {
        let asked = self.asked.take()?;
        let before = if let CheckRun::Failed { in_a_row, .. } = self.run { in_a_row } else { 0 };
        self.run = CheckRun::Failed { at: wall, in_a_row: before.saturating_add(1) };
        Some(asked.by_hand)
    }

    /// Whether the check under way takes too long.
    pub(super) fn overdue(&self, now: Instant) -> bool {
        self.asked.is_some_and(|asked| now.duration_since(asked.since) > CHECK_LIMIT)
    }

    /// The worker does something else first: the check's time starts then.
    pub(super) fn hold_the_check(&mut self, now: Instant) {
        if let Some(asked) = &mut self.asked {
            asked.since = now;
        }
    }

    pub(super) fn put_off(&mut self, wall: SystemTime) {
        self.later = Some(wall);
    }

    /// Whether the day the person asked for just ended.
    pub(super) fn later_ended(&mut self, wall: SystemTime) -> bool {
        self.later.is_some() && !later_holds(self.later, wall) && self.later.take().is_some()
    }

    /// Whether the connection's cost is to be looked at, for a card that says
    /// it.
    pub(super) fn look_at_connection(&mut self, shown: bool, now: Instant) -> bool {
        shown && look(&mut self.connection_seen, now)
    }

    /// Whether what an earlier update left is to be cleared.
    pub(super) fn clear(&mut self, now: Instant) -> bool {
        !self.cleared && look(&mut self.clear_tried, now)
    }

    pub(super) fn cleared(&mut self, nothing_left: bool) {
        self.cleared = nothing_left;
    }
}

/// Whether a minute went by since `last`, which is then now.
fn look(last: &mut Option<Instant>, now: Instant) -> bool {
    let due = last.is_none_or(|last| now.duration_since(last) >= LOOK_AGAIN);
    if due {
        *last = Some(now);
    }
    due
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CHECK_LIMIT, LOOK_AGAIN, Schedule};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    const HOUR: Duration = Duration::from_secs(3600);

    /// A Hexway started an hour ago, on both clocks.
    fn running() -> (Schedule, Instant, SystemTime) {
        let started = Instant::now();
        (Schedule::starting(started), started + HOUR, UNIX_EPOCH + 500_000 * HOUR)
    }

    #[test]
    fn nothing_goes_out_by_itself_with_the_switch_off_or_unanswered() {
        let (mut schedule, now, wall) = running();
        assert!(!schedule.check_by_itself(false, now, wall));
        assert!(!schedule.check_by_itself(false, now + 100 * HOUR, wall + 100 * HOUR));
        assert!(schedule.check_by_hand(now), "a click asks all the same");
    }

    #[test]
    fn one_check_goes_out_at_a_time_and_a_click_makes_it_the_person_s() {
        let (mut schedule, now, wall) = running();
        assert!(schedule.check_by_itself(true, now, wall));
        assert!(!schedule.check_by_itself(true, now, wall));
        assert!(!schedule.check_by_hand(now), "not asked twice");
        assert!(schedule.answered(wall), "the person waits for it");
        assert!(!schedule.check_by_itself(true, now + 23 * HOUR, wall + 23 * HOUR));
        assert!(schedule.check_by_itself(true, now + 24 * HOUR, wall + 24 * HOUR), "once a day");
        assert!(!schedule.answered(wall));
    }

    #[test]
    fn no_internet_counts_as_nothing_and_is_looked_at_again_soon_or_on_waking() {
        let (mut schedule, now, wall) = running();
        assert!(schedule.check_by_itself(true, now, wall));
        assert!(!schedule.no_internet(now));
        assert!(!schedule.check_by_itself(true, now + LOOK_AGAIN / 2, wall));
        schedule.woke();
        assert!(schedule.check_by_itself(true, now + LOOK_AGAIN / 2, wall));
        assert!(!schedule.no_internet(now));
        assert!(schedule.check_by_itself(true, now + LOOK_AGAIN, wall), "no hour's wait, as after a failure");
        assert!(!schedule.check_by_hand(now));
        assert!(schedule.no_internet(now), "the person clicked meanwhile: it is tried");
        assert_eq!(schedule.failed(wall), Some(true));
    }

    #[test]
    fn a_check_with_no_answer_fails_once_and_a_late_answer_still_counts() {
        let (mut schedule, now, wall) = running();
        assert!(schedule.check_by_itself(true, now, wall) && !schedule.overdue(now + CHECK_LIMIT));
        let late = now + CHECK_LIMIT + Duration::from_millis(1);
        assert!(schedule.overdue(late));
        assert_eq!(schedule.failed(wall), Some(false));
        assert_eq!(schedule.failed(wall), None, "its late failure is not a second one");
        assert!(!schedule.overdue(late) && !schedule.check_by_itself(true, late, wall + HOUR / 2));
        assert!(!schedule.answered(wall + HOUR / 2));
        assert!(!schedule.check_by_itself(true, late, wall + 2 * HOUR), "answered: the next day");
    }

    #[test]
    fn failures_in_a_row_wait_longer() {
        let (mut schedule, now, wall) = running();
        assert!(schedule.check_by_itself(true, now, wall));
        schedule.failed(wall);
        assert!(!schedule.check_by_itself(true, now, wall + HOUR / 2));
        assert!(schedule.check_by_itself(true, now, wall + HOUR));
        schedule.failed(wall);
        assert!(!schedule.check_by_itself(true, now, wall + HOUR));
        assert!(schedule.check_by_itself(true, now, wall + 4 * HOUR));
    }

    #[test]
    fn a_check_behind_a_download_is_not_late_for_it() {
        let (mut schedule, now, _) = running();
        assert!(schedule.check_by_hand(now));
        schedule.hold_the_check(now + 3 * CHECK_LIMIT);
        assert!(!schedule.overdue(now + 4 * CHECK_LIMIT) && schedule.overdue(now + 5 * CHECK_LIMIT));
    }

    #[test]
    fn later_ends_once_after_a_day() {
        let (mut schedule, _, wall) = running();
        assert!(!schedule.later_ended(wall));
        schedule.put_off(wall);
        assert!(!schedule.later_ended(wall + 23 * HOUR));
        assert!(schedule.later_ended(wall + 24 * HOUR) && !schedule.later_ended(wall + 25 * HOUR));
    }

    #[test]
    fn the_folder_is_cleared_until_nothing_is_left_and_the_cost_is_read_while_shown() {
        let (mut schedule, now, _) = running();
        assert!(schedule.clear(now) && !schedule.clear(now));
        schedule.cleared(false);
        assert!(!schedule.clear(now + LOOK_AGAIN / 2) && schedule.clear(now + LOOK_AGAIN));
        schedule.cleared(true);
        assert!(!schedule.clear(now + HOUR));
        assert!(!schedule.look_at_connection(false, now));
        assert!(schedule.look_at_connection(true, now) && !schedule.look_at_connection(true, now));
        assert!(schedule.look_at_connection(true, now + LOOK_AGAIN));
    }
}
