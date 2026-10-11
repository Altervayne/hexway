//! Civil dates on the proleptic Gregorian calendar, wall times, and instants
//! in seconds since 1970 UTC. Days convert to and from dates arithmetically,
//! so nothing steps over years, and every date kept lies in 1900 to 2200:
//! a value outside is refused, so no sum comes near the edge of `i64`.

/// The first and last years a date may hold.
pub const FIRST_YEAR: i32 = 1900;
pub const LAST_YEAR: i32 = 2200;

pub const SECONDS_PER_DAY: i64 = 86_400;

/// The day numbers of 1 January 1900 and 31 December 2200.
const FIRST_DAY: i64 = -25_567;
const LAST_DAY: i64 = 84_370;

// ###########
// # Weekday #
// ###########

/// A day of the week, Monday first, as Windows numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];

    /// 0 for Monday to 6 for Sunday.
    pub fn index(self) -> u8 {
        self as u8
    }

    /// The weekday `index` names, counting from Monday and wrapping.
    pub fn from_index(index: i64) -> Weekday {
        Weekday::ALL[index.rem_euclid(7) as usize]
    }

    /// Days from `start` forward to this weekday, 0 to 6.
    pub fn days_after(self, start: Weekday) -> i64 {
        (i64::from(self.index()) - i64::from(start.index())).rem_euclid(7)
    }
}

// #########
// # Dates #
// #########

/// A calendar date within the kept years.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CivilDate {
    pub year: i32,
    /// 1 for January.
    pub month: u8,
    pub day: u8,
}

impl CivilDate {
    /// The date, when it exists and lies within the kept years.
    pub fn new(year: i32, month: u8, day: u8) -> Option<CivilDate> {
        let valid = (FIRST_YEAR..=LAST_YEAR).contains(&year)
            && (1..=12).contains(&month)
            && day >= 1
            && day <= days_in_month(year, month);
        valid.then_some(CivilDate { year, month, day })
    }

    /// Days since 1 January 1970.
    pub fn day_number(self) -> i64 {
        // The era arithmetic of the days-from-civil conversion, on a year
        // that starts in March so the leap day falls last.
        let year = i64::from(self.year) - i64::from(self.month <= 2);
        let era = year.div_euclid(400);
        let year_of_era = year - era * 400;
        let month = i64::from(self.month);
        let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5
            + i64::from(self.day)
            - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }

    /// The date `days` after 1 January 1970, when it lies within the kept
    /// years.
    pub fn from_day_number(days: i64) -> Option<CivilDate> {
        if !(FIRST_DAY..=LAST_DAY).contains(&days) {
            return None;
        }
        let shifted = days + 719_468;
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted - era * 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_index = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * month_index + 2) / 5 + 1;
        let month = if month_index < 10 {
            month_index + 3
        } else {
            month_index - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        CivilDate::new(year as i32, month as u8, day as u8)
    }

    pub fn weekday(self) -> Weekday {
        // 1 January 1970 was a Thursday.
        Weekday::from_index(self.day_number() + 3)
    }

    /// The date `days` later, or earlier for a negative count.
    pub fn add_days(self, days: i64) -> Option<CivilDate> {
        CivilDate::from_day_number(self.day_number().checked_add(days)?)
    }

    /// 1 January of `year`, which callers keep within the kept years.
    pub fn first_of_year(year: i32) -> CivilDate {
        CivilDate {
            year,
            month: 1,
            day: 1,
        }
    }
}

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

// ##############
// # Wall times #
// ##############

/// A date and a time of day as a clock on a wall shows them, in no zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WallTime {
    pub date: CivilDate,
    /// Seconds since midnight.
    pub second: u32,
}

impl WallTime {
    /// The wall time `seconds` names, counted from 1970 as if it were UTC,
    /// within the kept years.
    pub fn from_wall_seconds(seconds: i64) -> Option<WallTime> {
        let date = CivilDate::from_day_number(seconds.div_euclid(SECONDS_PER_DAY))?;
        Some(WallTime {
            date,
            second: seconds.rem_euclid(SECONDS_PER_DAY) as u32,
        })
    }

    pub fn hour(self) -> u32 {
        self.second / 3600
    }

    pub fn minute(self) -> u32 {
        self.second / 60 % 60
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CivilDate, FIRST_DAY, LAST_DAY, WallTime, Weekday, days_in_month};

    #[test]
    fn every_kept_day_round_trips_and_the_weekdays_cycle() {
        let first = CivilDate::new(1900, 1, 1).expect("in range");
        assert_eq!(first.day_number(), FIRST_DAY);
        assert_eq!(first.weekday(), Weekday::Monday);
        let last = CivilDate::new(2200, 12, 31).expect("in range");
        assert_eq!(last.day_number(), LAST_DAY);
        let mut expected = first;
        for days in FIRST_DAY..=LAST_DAY {
            let date = CivilDate::from_day_number(days).expect("in range");
            assert_eq!(date, expected);
            assert_eq!(date.day_number(), days);
            assert_eq!(
                date.weekday().index(),
                ((days - FIRST_DAY) % 7) as u8,
                "{date:?}"
            );
            if days < LAST_DAY {
                expected = if expected.day < days_in_month(expected.year, expected.month) {
                    CivilDate {
                        day: expected.day + 1,
                        ..expected
                    }
                } else if expected.month < 12 {
                    CivilDate {
                        month: expected.month + 1,
                        day: 1,
                        ..expected
                    }
                } else {
                    CivilDate::first_of_year(expected.year + 1)
                };
            }
        }
        assert!(CivilDate::from_day_number(FIRST_DAY - 1).is_none());
        assert!(CivilDate::from_day_number(LAST_DAY + 1).is_none());
        assert!(CivilDate::from_day_number(i64::MAX).is_none());
        assert!(first.add_days(i64::MIN).is_none());
    }

    #[test]
    fn dates_that_do_not_exist_are_refused() {
        assert!(CivilDate::new(2026, 2, 29).is_none());
        assert!(CivilDate::new(2028, 2, 29).is_some());
        assert!(CivilDate::new(1900, 2, 29).is_none());
        assert!(CivilDate::new(2000, 2, 29).is_some());
        assert!(CivilDate::new(2026, 4, 31).is_none());
        assert!(CivilDate::new(2026, 13, 1).is_none());
        assert!(CivilDate::new(1899, 12, 31).is_none());
        assert!(CivilDate::new(2201, 1, 1).is_none());
        assert_eq!(
            CivilDate::new(2026, 10, 11).expect("a date").weekday(),
            Weekday::Sunday
        );
    }

    #[test]
    fn a_wall_time_splits_into_its_date_and_its_second() {
        let date = CivilDate::new(2026, 10, 5).expect("a date");
        let wall = WallTime {
            date,
            second: 10 * 3600 + 30 * 60,
        };
        assert_eq!(WallTime::from_wall_seconds(wall.wall_seconds()), Some(wall));
        assert_eq!((wall.hour(), wall.minute()), (10, 30));
        assert!(WallTime::from_wall_seconds(i64::MIN).is_none());
    }
}
