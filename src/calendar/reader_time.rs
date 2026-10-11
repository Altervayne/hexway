//! The date and zone arithmetic only the reader needs: days within a year,
//! wall times as plain seconds, a wall time placed in a zone across its
//! changes of offset, and the ids a vendor-prefixed zone id stands for.

// -- Crate Imports --
use super::civil::{CivilDate, SECONDS_PER_DAY, WallTime, is_leap_year};
use super::zone::ZoneRules;

/// The span checked on each side of a wall time for the offsets around it.
/// Zones change their offset at most a few times a year, never twice in it.
const AROUND: i64 = 86_400;

pub fn days_in_year(year: i32) -> i64 {
    if is_leap_year(year) { 366 } else { 365 }
}

impl CivilDate {
    /// Days from 1 January of its year, 0 for that day.
    pub fn day_of_year(self) -> i64 {
        self.day_number() - CivilDate::first_of_year(self.year).day_number()
    }
}

impl WallTime {
    pub fn midnight(date: CivilDate) -> WallTime {
        WallTime { date, second: 0 }
    }

    /// The wall time as seconds counted from 1970 as if it were UTC, the
    /// frame recurrences step in.
    pub fn wall_seconds(self) -> i64 {
        self.date.day_number() * SECONDS_PER_DAY + i64::from(self.second)
    }
}

/// The instant a wall time in `rules`' zone names. A time skipped by a
/// change of offset is read with the offset before the change, so it moves
/// forward by the gap; a time that happens twice is its first occurrence.
pub fn instant_of_wall(rules: &dyn ZoneRules, wall: i64) -> i64 {
    let before = i64::from(rules.offset_at(wall - AROUND));
    let after = i64::from(rules.offset_at(wall + AROUND));
    let holds = |instant: i64| instant + i64::from(rules.offset_at(instant)) == wall;
    let (early, late) = (wall - before, wall - after);
    match (holds(early), holds(late)) {
        (true, true) => early.min(late),
        (true, false) => early,
        (false, true) => late,
        (false, false) => wall - before,
    }
}

/// The ids to try for a zone written as `id`: as written, then without a
/// calendar vendor's prefix ("/mozilla.org/20070129_1/Europe/Paris").
pub fn zone_id_candidates(id: &str) -> Vec<&str> {
    const VENDORS: [&str; 3] = ["mozilla.org", "citadel.org", "softwarestudio.org"];
    let mut candidates = vec![id];
    let mut parts = id.splitn(4, '/');
    if let (Some(""), Some(vendor), Some(_), Some(rest)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    {
        if VENDORS.iter().any(|known| vendor.eq_ignore_ascii_case(known)) && !rest.is_empty() {
            candidates.push(rest);
        }
    }
    candidates
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{instant_of_wall, zone_id_candidates};
    use crate::calendar::test_support::{SummerZone, wall};
    use crate::calendar::zone::{FixedOffset, wall_of_instant};

    #[test]
    fn a_skipped_time_moves_forward_and_a_doubled_one_is_the_first() {
        let paris = SummerZone {
            standard: 3600,
            european: true,
        };
        // 29 March 2026: 02:00 jumps to 03:00 in Paris.
        let gap = instant_of_wall(&paris, wall(2026, 3, 29, 2, 30));
        assert_eq!(wall_of_instant(&paris, gap), wall(2026, 3, 29, 3, 30));
        // 25 October 2026: 02:00 to 03:00 happens twice; the first is summer.
        let doubled = instant_of_wall(&paris, wall(2026, 10, 25, 2, 30));
        assert_eq!(doubled, wall(2026, 10, 25, 0, 30));
        let plain = instant_of_wall(&paris, wall(2026, 7, 1, 9, 0));
        assert_eq!(plain, wall(2026, 7, 1, 7, 0));
        assert_eq!(instant_of_wall(&FixedOffset(-36_000), 0), 36_000);
        let new_york = SummerZone {
            standard: -5 * 3600,
            european: false,
        };
        // 8 March 2026: 02:30 does not happen in New York.
        let skipped = instant_of_wall(&new_york, wall(2026, 3, 8, 2, 30));
        assert_eq!(wall_of_instant(&new_york, skipped), wall(2026, 3, 8, 3, 30));
    }

    #[test]
    fn a_vendor_prefix_comes_off_as_a_second_candidate() {
        assert_eq!(
            zone_id_candidates("/mozilla.org/20070129_1/Europe/Paris"),
            ["/mozilla.org/20070129_1/Europe/Paris", "Europe/Paris"]
        );
        assert_eq!(
            zone_id_candidates("/citadel.org/20190914_1/America/New_York"),
            ["/citadel.org/20190914_1/America/New_York", "America/New_York"]
        );
        assert_eq!(zone_id_candidates("Europe/Paris"), ["Europe/Paris"]);
        assert_eq!(zone_id_candidates("/unknown.org/x/Europe/Paris").len(), 1);
    }
}
