//! Weeks as a regional format counts them: the day a week starts on, and the
//! rule that picks a year's first week. Windows' three rules are kept as
//! written; ISO 8601 is Monday with the four-day rule.

// -- Crate Imports --
use super::civil::{CivilDate, Weekday};

/// Which week of a year is its first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstWeek {
    /// The week holding 1 January.
    HoldsFirstDay,
    /// The first week whose seven days all lie in the year.
    FirstFullWeek,
    /// The first week with at least four days in the year.
    FirstFourDayWeek,
}

impl FirstWeek {
    /// The rule Windows numbers 0, 1 and 2.
    pub fn from_windows(number: u32) -> Option<FirstWeek> {
        match number {
            0 => Some(FirstWeek::HoldsFirstDay),
            1 => Some(FirstWeek::FirstFullWeek),
            2 => Some(FirstWeek::FirstFourDayWeek),
            _ => None,
        }
    }

    /// The days of the year a week must hold to be the first.
    fn days_needed(self) -> i64 {
        match self {
            FirstWeek::HoldsFirstDay => 1,
            FirstWeek::FirstFullWeek => 7,
            FirstWeek::FirstFourDayWeek => 4,
        }
    }
}

/// How weeks are counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeekRule {
    pub first_day: Weekday,
    pub first_week: FirstWeek,
}

/// A week number and the year it belongs to, which near 1 January may be
/// the year before or after the date's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeekOfYear {
    pub year: i32,
    pub week: u8,
}

impl WeekRule {
    pub const ISO: WeekRule = WeekRule {
        first_day: Weekday::Monday,
        first_week: FirstWeek::FirstFourDayWeek,
    };

    /// The day number week 1 of `year` starts on. Computed on day numbers, so
    /// a week reaching before the first kept year still counts.
    fn first_week_start(self, year: i32) -> i64 {
        let first = CivilDate::first_of_year(year);
        let offset = first.weekday().days_after(self.first_day);
        let start = first.day_number() - offset;
        if 7 - offset >= self.first_week.days_needed() {
            start
        } else {
            start + 7
        }
    }

    /// The week `date` falls in.
    pub fn week_of(self, date: CivilDate) -> WeekOfYear {
        let day = date.day_number();
        let mut year = date.year;
        if day < self.first_week_start(year) {
            year -= 1;
        } else if day >= self.first_week_start(year + 1) {
            year += 1;
        }
        let week = (day - self.first_week_start(year)) / 7 + 1;
        WeekOfYear {
            year,
            week: week as u8,
        }
    }

    /// The first day of week `week` of `year`, when that week exists.
    pub fn start_of_week(self, year: i32, week: u8) -> Option<CivilDate> {
        if week == 0 {
            return None;
        }
        let start = self.first_week_start(year) + (i64::from(week) - 1) * 7;
        let date = CivilDate::from_day_number(start)?;
        (self.week_of(date) == WeekOfYear { year, week }).then_some(date)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FirstWeek, WeekOfYear, WeekRule};
    use crate::calendar::civil::{CivilDate, Weekday};
    use crate::calendar::reader_time::days_in_year;

    /// Week 1's start found by looking, not by arithmetic: the first week
    /// start on or after 25 December before whose week holds enough days of
    /// the year.
    fn looked_up_first_week(rule: WeekRule, year: i32) -> i64 {
        let from = CivilDate::first_of_year(year).day_number() - 7;
        (from..from + 14)
            .find(|start| {
                let weekday = Weekday::from_index(start + 3);
                let first = CivilDate::first_of_year(year).day_number();
                let inside = (*start..start + 7)
                    .filter(|day| (first..first + days_in_year(year)).contains(day))
                    .count() as i64;
                weekday == rule.first_day
                    && inside >= rule.first_week.days_needed()
                    && start + 7 > first
            })
            .expect("a first week")
    }

    #[test]
    fn every_rule_and_first_day_counts_as_looking_does_from_1900_to_2200() {
        for first_day in Weekday::ALL {
            for first_week in [
                FirstWeek::HoldsFirstDay,
                FirstWeek::FirstFullWeek,
                FirstWeek::FirstFourDayWeek,
            ] {
                let rule = WeekRule {
                    first_day,
                    first_week,
                };
                let mut year = 1900;
                let mut week_one = looked_up_first_week(rule, 1900);
                let mut next_one = looked_up_first_week(rule, 1901);
                let mut date = CivilDate::new(1900, 1, 8).expect("a date");
                while date.year < 2200 {
                    let day = date.day_number();
                    if day >= next_one {
                        year += 1;
                        week_one = next_one;
                        next_one = looked_up_first_week(rule, year + 1);
                    }
                    let expected = WeekOfYear {
                        year,
                        week: ((day - week_one) / 7 + 1) as u8,
                    };
                    assert_eq!(rule.week_of(date), expected, "{rule:?} {date:?}");
                    date = date.add_days(1).expect("a date");
                }
            }
        }
    }

    #[test]
    fn iso_weeks_match_known_years_and_week_53_exists_where_it_should() {
        let iso = WeekRule::ISO;
        let date = |year, month, day| CivilDate::new(year, month, day).expect("a date");
        assert_eq!(iso.week_of(date(2026, 10, 11)), WeekOfYear { year: 2026, week: 41 });
        assert_eq!(iso.week_of(date(2021, 1, 3)), WeekOfYear { year: 2020, week: 53 });
        assert_eq!(iso.week_of(date(2024, 12, 30)), WeekOfYear { year: 2025, week: 1 });
        assert_eq!(iso.start_of_week(2026, 42), Some(date(2026, 10, 12)));
        assert_eq!(iso.start_of_week(2020, 53), Some(date(2020, 12, 28)));
        assert_eq!(iso.start_of_week(2026, 53), Some(date(2026, 12, 28)));
        assert_eq!(iso.start_of_week(2025, 53), None);
        assert_eq!(iso.start_of_week(2026, 0), None);
        let united_states = WeekRule {
            first_day: Weekday::Sunday,
            first_week: FirstWeek::HoldsFirstDay,
        };
        assert_eq!(
            united_states.week_of(date(2026, 10, 11)),
            WeekOfYear { year: 2026, week: 42 }
        );
        assert_eq!(FirstWeek::from_windows(2), Some(FirstWeek::FirstFourDayWeek));
        assert_eq!(FirstWeek::from_windows(3), None);
    }
}
