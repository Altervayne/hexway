//! How long a fetch may take. Each network call has its own limit, which a
//! server that sends a byte now and then never meets; so a check also ends
//! after a while as a whole, and a download when a whole minute brought next
//! to nothing.

// -- Std Imports --
use std::time::{Duration, Instant};

/// The longest check, from the first call to the last byte.
pub(in crate::app) const CHECK_LIMIT: Duration = Duration::from_secs(30);

const MINUTE: Duration = Duration::from_secs(60);
/// The least a minute of a download brings: 8 KB a second.
const LEAST_A_MINUTE: u64 = 60 * 8 * 1024;

/// The pace of a download, minute by minute.
pub(super) struct Pace {
    since: Instant,
    received: u64,
}

impl Pace {
    pub(super) fn starting(now: Instant) -> Pace {
        Pace { since: now, received: 0 }
    }

    /// Whether the minute that just ended was too slow, `received` bytes
    /// having come in all.
    pub(super) fn too_slow(&mut self, received: u64, now: Instant) -> bool {
        if now.duration_since(self.since) < MINUTE {
            return false;
        }
        let slow = received.saturating_sub(self.received) < LEAST_A_MINUTE;
        *self = Pace { since: now, received };
        slow
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LEAST_A_MINUTE, MINUTE, Pace};
    use std::time::{Duration, Instant};

    #[test]
    fn a_minute_that_brought_next_to_nothing_ends_it_and_an_early_burst_does_not_help() {
        let start = Instant::now();
        let mut pace = Pace::starting(start);
        assert!(!pace.too_slow(0, start + MINUTE - Duration::from_millis(1)), "the minute is not over");
        assert!(!pace.too_slow(50 * LEAST_A_MINUTE, start + MINUTE));
        assert!(!pace.too_slow(51 * LEAST_A_MINUTE, start + 2 * MINUTE));
        assert!(pace.too_slow(52 * LEAST_A_MINUTE - 1, start + 3 * MINUTE));
    }
}
