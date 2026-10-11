//! A rule stepped period by period from its first instance, which always
//! counts as the first. A rule with no `COUNT` jumps arithmetically to the
//! first period the kept range needs, so a daily meeting since 1998 costs a
//! handful of steps; one with `COUNT` is counted from the start. Every
//! period and every candidate is a step, under the step cap and the time
//! budget, and every date stays within the kept years.

// -- Crate Imports --
use super::periods::{period_dates, period_of, period_start, period_step};
use super::rule::RecurrenceRule;
use crate::calendar::budget::Budget;
use crate::calendar::civil::{SECONDS_PER_DAY, WallTime};

/// Steps one rule may take before its instances are dropped.
pub const STEP_CAP: u32 = 100_000;

/// The wall times an expansion keeps starts within, both ends included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallRange {
    pub first: i64,
    pub last: i64,
}

impl WallRange {
    pub fn holds(self, wall: i64) -> bool {
        (self.first..=self.last).contains(&wall)
    }
}

/// What an expansion gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expanded {
    /// The kept starts, as wall times, in order.
    Starts(Vec<i64>),
    TooManySteps,
    OutOfTime,
}

/// The starts of `rule` from `start` within `keep`, as wall times in the
/// event's own frame. `until` is the last wall time the rule may reach.
pub fn expand_rule(
    rule: &RecurrenceRule,
    start: i64,
    until: Option<i64>,
    keep: WallRange,
    budget: &mut Budget<'_>,
) -> Expanded {
    let Some(first) = WallTime::from_wall_seconds(start) else {
        return Expanded::Starts(Vec::new());
    };
    let time_of_day = i64::from(first.second);
    let anchor = first.date;
    let mut starts = Vec::new();
    if keep.holds(start) {
        starts.push(start);
    }
    let first_period = period_of(rule, anchor);
    let step = period_step(rule);
    let mut period = first_period;
    if rule.count.is_none() {
        if let Some(target) = WallTime::from_wall_seconds(keep.first) {
            let target = period_of(rule, target.date);
            if target > first_period {
                period = first_period + (target - first_period) / step * step;
            }
        }
    }
    let mut emitted: u32 = 1;
    let mut steps: u32 = 0;
    let mut take_step = |budget: &mut Budget<'_>| -> Option<Expanded> {
        steps += 1;
        if steps > STEP_CAP {
            return Some(Expanded::TooManySteps);
        }
        (!budget.step()).then_some(Expanded::OutOfTime)
    };
    loop {
        if let Some(stop) = take_step(budget) {
            return stop;
        }
        let Some(period_first) = period_start(rule, period) else {
            break;
        };
        let period_wall = period_first.day_number() * SECONDS_PER_DAY;
        if period_wall > keep.last || until.is_some_and(|until| period_wall > until) {
            break;
        }
        for date in period_dates(rule, period, anchor) {
            if let Some(stop) = take_step(budget) {
                return stop;
            }
            let wall = date.day_number() * SECONDS_PER_DAY + time_of_day;
            if wall <= start {
                continue;
            }
            if until.is_some_and(|until| wall > until)
                || rule.count.is_some_and(|count| emitted >= count)
            {
                return Expanded::Starts(starts);
            }
            emitted += 1;
            if keep.holds(wall) {
                starts.push(wall);
            }
        }
        period += step;
    }
    Expanded::Starts(starts)
}
