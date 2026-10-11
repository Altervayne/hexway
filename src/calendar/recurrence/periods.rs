//! The dates one period of a rule holds: one day, one week from the rule's
//! week start, one month or one year, expanded and limited by the `BY` parts
//! as RFC 5545's table says, then picked by `BYSETPOS`. A day a month lacks
//! (31 April, 30 February) is skipped, never moved.

// -- Crate Imports --
use super::rule::{DayEntry, Frequency, RecurrenceRule};
use crate::calendar::civil::{CivilDate, days_in_month};
use crate::calendar::reader_time::days_in_year;

/// Where a period starts, as a number that steps by one per period: a day
/// number, the day number a week starts on, `year * 12 + month - 1`, or a
/// year.
pub type PeriodIndex = i64;

/// The period `date` falls in.
pub fn period_of(rule: &RecurrenceRule, date: CivilDate) -> PeriodIndex {
    match rule.frequency {
        Frequency::Daily => date.day_number(),
        Frequency::Weekly => date.day_number() - date.weekday().days_after(rule.week_start),
        Frequency::Monthly => i64::from(date.year) * 12 + i64::from(date.month) - 1,
        Frequency::Yearly => i64::from(date.year),
    }
}

/// How many periods `count` steps of the rule's interval cover, in period
/// units.
pub fn period_step(rule: &RecurrenceRule) -> i64 {
    let unit = if rule.frequency == Frequency::Weekly { 7 } else { 1 };
    unit * i64::from(rule.interval)
}

/// The first day of period `period`, when it is a kept date.
pub fn period_start(rule: &RecurrenceRule, period: PeriodIndex) -> Option<CivilDate> {
    match rule.frequency {
        Frequency::Daily | Frequency::Weekly => CivilDate::from_day_number(period),
        Frequency::Monthly => {
            let year = i32::try_from(period.div_euclid(12)).ok()?;
            CivilDate::new(year, (period.rem_euclid(12) + 1) as u8, 1)
        }
        Frequency::Yearly => CivilDate::new(i32::try_from(period).ok()?, 1, 1),
    }
}

/// The dates period `period` holds, sorted, for an event first on `anchor`.
pub fn period_dates(rule: &RecurrenceRule, period: PeriodIndex, anchor: CivilDate) -> Vec<CivilDate> {
    let Some(start) = period_start(rule, period) else {
        return Vec::new();
    };
    let month_ok = |date: &CivilDate| rule.by_month.is_empty() || rule.by_month.contains(&date.month);
    let mut dates: Vec<CivilDate> = match rule.frequency {
        Frequency::Daily => std::iter::once(start)
            .filter(|date| month_ok(date) && month_day_ok(rule, *date))
            .filter(|date| rule.by_day.is_empty() || matches_days(&rule.by_day, *date, Scope::Month))
            .collect(),
        Frequency::Weekly => {
            let weekdays: Vec<_> = if rule.by_day.is_empty() {
                vec![anchor.weekday()]
            } else {
                rule.by_day.iter().map(|entry| entry.weekday).collect()
            };
            weekdays
                .into_iter()
                .filter_map(|weekday| start.add_days(weekday.days_after(rule.week_start)))
                .filter(|date| month_ok(date) && month_day_ok(rule, *date))
                .collect()
        }
        Frequency::Monthly if !month_ok(&start) => Vec::new(),
        Frequency::Monthly => month_dates(rule, start.year, start.month, anchor),
        Frequency::Yearly => year_dates(rule, start.year, anchor),
    };
    dates.sort_unstable();
    dates.dedup();
    pick_positions(&rule.by_set_pos, dates)
}

/// What a `BYDAY` ordinal counts within.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Month,
    Year,
}

/// Whether `date` is one of `entries`: its weekday, and its place among
/// that weekday's days of the month or year when an ordinal is given.
fn matches_days(entries: &[DayEntry], date: CivilDate, scope: Scope) -> bool {
    let (index, length) = match scope {
        Scope::Month => (
            i64::from(date.day) - 1,
            i64::from(days_in_month(date.year, date.month)),
        ),
        Scope::Year => (date.day_of_year(), days_in_year(date.year)),
    };
    entries.iter().any(|entry| {
        entry.weekday == date.weekday()
            && entry.ordinal.is_none_or(|ordinal| {
                let ordinal = i64::from(ordinal);
                if ordinal > 0 {
                    index / 7 + 1 == ordinal
                } else {
                    (length - 1 - index) / 7 + 1 == -ordinal
                }
            })
    })
}

/// Whether `date` is one of the rule's month days, when it names any.
fn month_day_ok(rule: &RecurrenceRule, date: CivilDate) -> bool {
    rule.by_month_day.is_empty()
        || rule
            .by_month_day
            .iter()
            .any(|day| month_day(date.year, date.month, *day) == Some(date))
}

/// Month day `day` of a month, counting back from its end when negative.
fn month_day(year: i32, month: u8, day: i8) -> Option<CivilDate> {
    let length = i16::from(days_in_month(year, month));
    let day = if day < 0 {
        length + 1 + i16::from(day)
    } else {
        i16::from(day)
    };
    u8::try_from(day).ok().and_then(|day| CivilDate::new(year, month, day))
}

/// One month's dates for a `MONTHLY` rule, or for a `YEARLY` one that names
/// its months; ordinals count within the month.
fn month_dates(rule: &RecurrenceRule, year: i32, month: u8, anchor: CivilDate) -> Vec<CivilDate> {
    if !rule.by_month_day.is_empty() {
        return rule
            .by_month_day
            .iter()
            .filter_map(|day| month_day(year, month, *day))
            .filter(|date| rule.by_day.is_empty() || matches_days(&rule.by_day, *date, Scope::Month))
            .collect();
    }
    if !rule.by_day.is_empty() {
        return (1..=days_in_month(year, month))
            .filter_map(|day| CivilDate::new(year, month, day))
            .filter(|date| matches_days(&rule.by_day, *date, Scope::Month))
            .collect();
    }
    CivilDate::new(year, month, anchor.day).into_iter().collect()
}

/// One year's dates for a `YEARLY` rule.
fn year_dates(rule: &RecurrenceRule, year: i32, anchor: CivilDate) -> Vec<CivilDate> {
    if !rule.by_month.is_empty() {
        return rule
            .by_month
            .iter()
            .flat_map(|month| month_dates(rule, year, *month, anchor))
            .collect();
    }
    if !rule.by_month_day.is_empty() {
        return (1..=12)
            .flat_map(|month| month_dates(rule, year, month, anchor))
            .collect();
    }
    if !rule.by_day.is_empty() {
        let Some(first) = CivilDate::new(year, 1, 1) else {
            return Vec::new();
        };
        return (0..days_in_year(year))
            .filter_map(|offset| first.add_days(offset))
            .filter(|date| matches_days(&rule.by_day, *date, Scope::Year))
            .collect();
    }
    CivilDate::new(year, anchor.month, anchor.day).into_iter().collect()
}

/// The dates `positions` pick from a period's sorted set, 1 for the first and
/// -1 for the last; all of them when none is given.
fn pick_positions(positions: &[i16], dates: Vec<CivilDate>) -> Vec<CivilDate> {
    if positions.is_empty() {
        return dates;
    }
    let length = dates.len() as i64;
    let mut picked: Vec<CivilDate> = positions
        .iter()
        .filter_map(|position| {
            let position = i64::from(*position);
            let index = if position > 0 {
                position - 1
            } else {
                length + position
            };
            usize::try_from(index).ok().and_then(|index| dates.get(index).copied())
        })
        .collect();
    picked.sort_unstable();
    picked.dedup();
    picked
}
