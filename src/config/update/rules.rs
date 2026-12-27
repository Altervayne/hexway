//! What to make of an answer, and when to ask again. Pure:
//! the caller reads the clock and keeps the state.

// -- Std Imports --
use std::time::{Duration, SystemTime};

// -- Crate Imports --
use super::version::UpdateVersion;

const HOUR: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// How long Hexway runs before its first check.
const AFTER_START: Duration = Duration::from_secs(2 * 60);
/// The wait after the first, the second and every later failure in a row.
const AFTER_FAILURE: [Duration; 3] = [HOUR, Duration::from_secs(4 * 60 * 60), DAY];

/// An offered version against the running one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Newer,
    Same,
    Older,
}

/// The answer is older than the last one: its serial is below the highest
/// seen. It is an error, and says nothing of what is newest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaleAnswer;

/// The checks of this run of Hexway so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckRun {
    NotChecked,
    Succeeded,
    /// The last one failed, the `in_a_row`th to do so.
    Failed { at: SystemTime, in_a_row: u32 },
}

pub fn judge(
    serial: u64,
    offered: UpdateVersion,
    running: UpdateVersion,
    highest_serial: u64,
) -> Result<Standing, StaleAnswer> {
    if serial < highest_serial {
        return Err(StaleAnswer);
    }
    Ok(match offered.cmp(&running) {
        std::cmp::Ordering::Greater => Standing::Newer,
        std::cmp::Ordering::Equal => Standing::Same,
        std::cmp::Ordering::Less => Standing::Older,
    })
}

/// Whether "Later", said at `said_at` in this run, still holds: for a day. The
/// next start knows nothing of it.
pub fn later_holds(said_at: Option<SystemTime>, now: SystemTime) -> bool {
    said_at.is_some_and(|said_at| now.duration_since(said_at).is_ok_and(|since| since < DAY))
}

/// Whether an automatic check is due: 2 minutes after the start, then a day
/// after the last success; after a failure, when its wait is over. A clock set
/// back behind the last success or failure makes one due.
pub fn check_due(since_start: Duration, run: CheckRun, last_success: Option<SystemTime>, now: SystemTime) -> bool {
    let waited = |from: SystemTime, wait: Duration| now.duration_since(from).map_or(true, |since| since >= wait);
    if since_start < AFTER_START {
        return false;
    }
    match run {
        CheckRun::NotChecked => true,
        CheckRun::Succeeded => last_success.is_none_or(|last| waited(last, DAY)),
        CheckRun::Failed { at, in_a_row } => {
            let step = (in_a_row.max(1) as usize - 1).min(AFTER_FAILURE.len() - 1);
            waited(at, AFTER_FAILURE[step])
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CheckRun, DAY, HOUR, StaleAnswer, Standing, check_due, judge, later_holds};
    use crate::config::update::UpdateVersion;
    use std::time::{Duration, UNIX_EPOCH};

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn versions_stand_newer_same_or_older_and_an_old_serial_is_an_error() {
        let version = |text| UpdateVersion::parse(text).unwrap();
        let running = version("1.4.0");
        assert_eq!(judge(5, version("1.4.1"), running, 5), Ok(Standing::Newer));
        assert_eq!(judge(6, running, running, 5), Ok(Standing::Same));
        assert_eq!(judge(5, version("1.3.9"), running, 0), Ok(Standing::Older));
        assert_eq!(judge(4, running, running, 5), Err(StaleAnswer));
        assert_eq!(judge(4, version("2.0.0"), running, 5), Err(StaleAnswer));
    }

    #[test]
    fn later_lasts_a_day() {
        let said = UNIX_EPOCH + 10 * DAY;
        assert!(!later_holds(None, said));
        assert!(later_holds(Some(said), said + DAY - SECOND));
        assert!(!later_holds(Some(said), said + DAY));
        assert!(!later_holds(Some(said), said - SECOND), "a clock set back asks again");
    }

    #[test]
    fn a_check_is_due_after_the_start_then_daily_and_after_failures_later_each_time() {
        let at = UNIX_EPOCH + 10 * DAY;
        let started = 3 * HOUR;
        assert!(!check_due(119 * SECOND, CheckRun::NotChecked, None, at));
        assert!(check_due(120 * SECOND, CheckRun::NotChecked, Some(at), at), "each start checks");
        assert!(!check_due(started, CheckRun::Succeeded, Some(at), at + DAY - SECOND));
        assert!(check_due(started, CheckRun::Succeeded, Some(at), at + DAY));
        assert!(check_due(started, CheckRun::Succeeded, None, at));
        for (in_a_row, wait) in [(1, HOUR), (2, 4 * HOUR), (3, DAY), (9, DAY)] {
            let failed = CheckRun::Failed { at, in_a_row };
            assert!(!check_due(started, failed, None, at + wait - SECOND), "{in_a_row}");
            assert!(check_due(started, failed, None, at + wait), "{in_a_row}");
        }
        assert!(check_due(started, CheckRun::Succeeded, Some(at), at - SECOND), "the clock went back");
        assert!(check_due(started, CheckRun::Failed { at, in_a_row: 2 }, None, at - SECOND));
    }
}
