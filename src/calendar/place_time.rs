//! The time in another zone as a world clock or a time answer shows it: the
//! wall time there, its offset from UTC, and how many days its date stands
//! from the local one, so 23:52 in Tokyo can say "tomorrow".

// -- Crate Imports --
use super::civil::WallTime;
use super::zone::{ZoneRules, wall_of_instant};

/// The time in a zone at one instant, against the local zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceTime {
    pub wall: WallTime,
    /// Seconds east of UTC there.
    pub offset: i32,
    /// Its date less the local date, in days: 1 for tomorrow there.
    pub days_from_local: i64,
}

impl PlaceTime {
    /// The time `there` at `instant`, in seconds since 1970 UTC, against
    /// `local`; `None` outside the kept years.
    pub fn at(there: &dyn ZoneRules, local: &dyn ZoneRules, instant: i64) -> Option<PlaceTime> {
        let wall = WallTime::from_wall_seconds(wall_of_instant(there, instant))?;
        let here = WallTime::from_wall_seconds(wall_of_instant(local, instant))?;
        Some(PlaceTime {
            wall,
            offset: there.offset_at(instant),
            days_from_local: wall.date.day_number() - here.date.day_number(),
        })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::PlaceTime;
    use crate::calendar::FixedOffset;

    /// Sunday 11 October 2026, 23:00 UTC.
    const LATE: i64 = 1_791_759_600;

    #[test]
    fn a_place_says_how_far_its_day_is_from_ours() {
        let tokyo = PlaceTime::at(&FixedOffset(9 * 3600), &FixedOffset(0), LATE).expect("a time");
        assert_eq!((tokyo.wall.hour(), tokyo.days_from_local, tokyo.offset), (8, 1, 32_400));
        let hawaii = PlaceTime::at(&FixedOffset(-10 * 3600), &FixedOffset(14 * 3600), LATE)
            .expect("a time");
        assert_eq!(hawaii.days_from_local, -1);
        let same = PlaceTime::at(&FixedOffset(3600), &FixedOffset(0), LATE).expect("a time");
        assert_eq!((same.wall.hour(), same.days_from_local), (0, 1));
    }
}
