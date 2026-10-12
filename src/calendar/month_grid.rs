//! The month as the calendar panel lays it out: always six rows of seven
//! days from the first day of the week on or before the 1st, so moving from
//! one month to the next never changes the panel's height. Days of the
//! months either side fill the rows they share.

// -- Crate Imports --
use super::civil::{CivilDate, Weekday};

/// The days a month's grid shows: six weeks.
pub const GRID_DAYS: usize = 42;

/// The six weeks shown for `month` of `year` with weeks starting on
/// `first_day`, row by row; `None` for a month whose grid leaves the kept
/// years.
pub fn month_grid(year: i32, month: u8, first_day: Weekday) -> Option<[CivilDate; GRID_DAYS]> {
    let first = CivilDate::new(year, month, 1)?;
    let start = first.add_days(-first.weekday().days_after(first_day))?;
    start.add_days(GRID_DAYS as i64 - 1)?;
    let mut days = [start; GRID_DAYS];
    for (offset, day) in days.iter_mut().enumerate() {
        *day = start.add_days(offset as i64)?;
    }
    Some(days)
}

/// The month `steps` months after `month` of `year`, or before for a
/// negative count.
pub fn month_step(year: i32, month: u8, steps: i32) -> (i32, u8) {
    let index = year * 12 + i32::from(month) - 1 + steps;
    (index.div_euclid(12), (index.rem_euclid(12) + 1) as u8)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GRID_DAYS, month_grid, month_step};
    use crate::calendar::civil::{CivilDate, Weekday};

    #[test]
    fn every_month_shows_six_rows_from_its_first_day_on_every_week_start() {
        for year in 1900..=2200 {
            for month in 1..=12u8 {
                for first_day in Weekday::ALL {
                    let Some(days) = month_grid(year, month, first_day) else {
                        assert!(
                            (year == 1900 && month == 1) || (year == 2200 && month == 12),
                            "{year}-{month} {first_day:?}"
                        );
                        continue;
                    };
                    assert_eq!(days[0].weekday(), first_day);
                    let first = CivilDate::new(year, month, 1).expect("a date");
                    let offset = days.iter().position(|day| *day == first).expect("the 1st");
                    assert!(offset < 7, "{year}-{month}: the 1st sits in the first row");
                    for pair in days.windows(2) {
                        assert_eq!(pair[0].add_days(1), Some(pair[1]));
                    }
                    let in_month = days.iter().filter(|day| day.month == month).count();
                    assert_eq!(in_month, usize::from(crate::calendar::civil::days_in_month(year, month)));
                    assert_eq!(days.len(), GRID_DAYS);
                }
            }
        }
    }

    #[test]
    fn months_step_across_years_both_ways() {
        assert_eq!(month_step(2026, 10, 1), (2026, 11));
        assert_eq!(month_step(2026, 12, 1), (2027, 1));
        assert_eq!(month_step(2026, 1, -1), (2025, 12));
        assert_eq!(month_step(2026, 10, -22), (2024, 12));
        assert_eq!(month_step(2026, 10, 0), (2026, 10));
    }
}
