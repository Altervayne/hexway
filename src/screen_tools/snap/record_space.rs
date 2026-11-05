//! The free space a recording needs on its folder's volume. A start needs
//! 1 GB; under 8 GB, and again under 2 GB, the start says how little is left;
//! while it records, the room is read every 5 seconds and the recording stops
//! and keeps its file once it is under 300 MB. A file is never stopped for
//! its own size. Room that cannot be read refuses nothing and stops nothing.

// -- Std Imports --
use std::time::Duration;

const MEGABYTE: u64 = 1 << 20;
const GIGABYTE: u64 = 1 << 30;

/// The least room a recording starts with.
pub const START_FLOOR: u64 = GIGABYTE;

/// The room a running recording stops at.
pub const STOP_FLOOR: u64 = 300 * MEGABYTE;

/// Under this, the start says the room is low.
const LOW_LINE: u64 = 2 * GIGABYTE;

/// Under this, the start says the room is limited.
const LIMITED_LINE: u64 = 8 * GIGABYTE;

/// How often a running recording reads the room left.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(5);

/// What a start says about the room left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpaceLine {
    /// Under 2 GB.
    Low,
    /// Under 8 GB.
    Limited,
}

/// Whether a recording may start with the room left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartSpace {
    Refused,
    /// It starts, with the line to say about the room, when there is one.
    Enough(Option<SpaceLine>),
}

/// Whether a recording starts with `free` bytes left, when known.
pub fn start_space(free: Option<u64>) -> StartSpace {
    match free {
        Some(free) if free < START_FLOOR => StartSpace::Refused,
        Some(free) if free < LOW_LINE => StartSpace::Enough(Some(SpaceLine::Low)),
        Some(free) if free < LIMITED_LINE => StartSpace::Enough(Some(SpaceLine::Limited)),
        _ => StartSpace::Enough(None),
    }
}

/// Whether a running recording goes on with `free` bytes left, when known.
pub fn keeps_recording(free: Option<u64>) -> bool {
    free.is_none_or(|free| free >= STOP_FLOOR)
}

/// When a running recording next reads the room left, on its own clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpaceChecks {
    next: Duration,
}

impl SpaceChecks {
    /// Checks every interval from `start`, where the start's own check was.
    pub fn from(start: Duration) -> SpaceChecks {
        SpaceChecks { next: start + CHECK_INTERVAL }
    }

    /// Whether a check is due at `now`; a due check sets the next one an
    /// interval later.
    pub fn due(&mut self, now: Duration) -> bool {
        if now < self.next {
            return false;
        }
        self.next = now + CHECK_INTERVAL;
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CHECK_INTERVAL, SpaceChecks, SpaceLine, StartSpace, keeps_recording, start_space};
    use std::time::Duration;

    const MEGABYTE: u64 = 1 << 20;
    const GIGABYTE: u64 = 1 << 30;

    #[test]
    fn a_start_needs_a_gigabyte_and_says_so_under_eight_and_two() {
        assert_eq!(start_space(Some(GIGABYTE - 1)), StartSpace::Refused);
        assert_eq!(start_space(Some(0)), StartSpace::Refused);
        assert_eq!(start_space(Some(GIGABYTE)), StartSpace::Enough(Some(SpaceLine::Low)));
        assert_eq!(start_space(Some(2 * GIGABYTE - 1)), StartSpace::Enough(Some(SpaceLine::Low)));
        assert_eq!(start_space(Some(2 * GIGABYTE)), StartSpace::Enough(Some(SpaceLine::Limited)));
        assert_eq!(start_space(Some(8 * GIGABYTE - 1)), StartSpace::Enough(Some(SpaceLine::Limited)));
        assert_eq!(start_space(Some(8 * GIGABYTE)), StartSpace::Enough(None));
        assert_eq!(start_space(None), StartSpace::Enough(None), "room that cannot be read refuses nothing");
    }

    #[test]
    fn a_recording_stops_under_three_hundred_megabytes_and_never_for_its_size() {
        assert!(keeps_recording(Some(300 * MEGABYTE)));
        assert!(!keeps_recording(Some(300 * MEGABYTE - 1)));
        assert!(keeps_recording(Some(u64::MAX)));
        assert!(keeps_recording(None));
    }

    #[test]
    fn the_room_is_read_every_five_seconds_from_the_start() {
        let start = Duration::from_millis(400);
        let mut checks = SpaceChecks::from(start);
        assert!(!checks.due(start));
        assert!(!checks.due(start + CHECK_INTERVAL - Duration::from_millis(1)));
        assert!(checks.due(start + CHECK_INTERVAL));
        assert!(!checks.due(start + CHECK_INTERVAL + Duration::from_secs(1)), "once per interval");
        let late = start + CHECK_INTERVAL * 3;
        assert!(checks.due(late), "a late check runs once");
        assert!(!checks.due(late + Duration::from_secs(4)));
        assert!(checks.due(late + CHECK_INTERVAL));
    }
}
