//! Where one event's instances start, as wall times in its own frame: the
//! first instance, the repeats its rule gives, the extra dates, less the
//! excluded ones; and which of a series' instances an override replaces.
//! Overrides attach to the first event of their `UID` in the same file only.

// -- Std Imports --
use std::collections::HashMap;

// -- Crate Imports --
use super::agenda::EventFlags;
use super::budget::Budget;
use super::civil::SECONDS_PER_DAY;
use super::ics::{DateValue, EventRecord};
use super::recurrence::{Expanded, RuleEnd, WallRange, expand_rule, parse_rule};
use super::reader_time::instant_of_wall;
use super::zone::{ZoneRules, wall_of_instant};
use super::zone_book::{ZoneBook, wall_of};

/// What an override's original start names: a day, or an instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Original {
    Day(i64),
    Instant(i64),
}

/// An instance of a series that an override replaces.
pub struct Suppression {
    master: usize,
    original: Original,
}

/// An instance, as a suppression is checked against it.
pub struct Suppressed {
    pub master: usize,
    /// The day number of its start in its own frame.
    pub day: i64,
    pub instant: i64,
}

impl Suppression {
    pub fn covers(&self, instance: &Suppressed) -> bool {
        self.master == instance.master
            && match self.original {
                Original::Day(day) => day == instance.day,
                Original::Instant(instant) => instant == instance.instant,
            }
    }
}

/// Every instance the file's overrides replace.
pub fn suppressions(
    events: &[EventRecord],
    book: &mut ZoneBook<'_>,
    budget: &mut Budget<'_>,
) -> Vec<Suppression> {
    let mut masters: HashMap<&str, usize> = HashMap::new();
    for (index, event) in events.iter().enumerate() {
        if let (None, Some(uid)) = (&event.replaces, &event.uid) {
            masters.entry(uid.as_str()).or_insert(index);
        }
    }
    events
        .iter()
        .filter_map(|event| {
            let original = event.replaces.as_ref()?;
            let master = *masters.get(event.uid.as_ref()?.as_str())?;
            let original = match original {
                DateValue::Date(date) => Original::Day(date.day_number()),
                timed => Original::Instant(book.instant(timed, budget)),
            };
            Some(Suppression { master, original })
        })
        .collect()
}

/// The wall times `record`'s instances start at within `span`, in the frame
/// `rules` gives; flags note a repeat that is unread or dropped.
pub fn event_starts(
    record: &EventRecord,
    rules: &dyn ZoneRules,
    span: (i64, i64),
    book: &mut ZoneBook<'_>,
    budget: &mut Budget<'_>,
    flags: &mut EventFlags,
) -> Vec<i64> {
    let keep = WallRange {
        first: span.0,
        last: span.1,
    };
    let start = wall_of(&record.start);
    let all_day = record.start.is_date();
    let only_first = || if keep.holds(start) { vec![start] } else { Vec::new() };
    let mut starts = match (&record.rule, &record.replaces) {
        (Some((text, _)), None) => match parse_rule(text) {
            Ok(rule) => {
                let until = rule.until.map(|end| match end {
                    RuleEnd::Date(day) if all_day => day * SECONDS_PER_DAY,
                    RuleEnd::Date(day) => (day + 1) * SECONDS_PER_DAY - 1,
                    RuleEnd::Utc(instant) => wall_of_instant(rules, instant),
                    RuleEnd::Wall(wall) => wall,
                });
                match expand_rule(&rule, start, until, keep, budget) {
                    Expanded::Starts(starts) => starts,
                    Expanded::TooManySteps => {
                        flags.repeat_dropped = true;
                        return Vec::new();
                    }
                    Expanded::OutOfTime => Vec::new(),
                }
            }
            Err(_) => {
                flags.repeat_unread = true;
                only_first()
            }
        },
        _ => only_first(),
    };
    let time_of_day = start.rem_euclid(SECONDS_PER_DAY);
    // A date written for a timed event, or a time for an all-day one, is
    // read as that day at the event's own time.
    let in_frame = |value: &DateValue, book: &mut ZoneBook<'_>, budget: &mut Budget<'_>| match value {
        DateValue::Date(date) if all_day => date.day_number() * SECONDS_PER_DAY,
        DateValue::Date(date) => date.day_number() * SECONDS_PER_DAY + time_of_day,
        timed => {
            let wall = wall_of_instant(rules, book.instant(timed, budget));
            if all_day {
                wall.div_euclid(SECONDS_PER_DAY) * SECONDS_PER_DAY
            } else {
                wall
            }
        }
    };
    for extra in &record.extra_dates {
        let wall = in_frame(extra, book, budget);
        if keep.holds(wall) {
            starts.push(wall);
        }
    }
    for excluded in &record.excluded_dates {
        match excluded {
            DateValue::Date(date) => {
                let day = date.day_number();
                starts.retain(|wall| wall.div_euclid(SECONDS_PER_DAY) != day);
            }
            timed => {
                let instant = book.instant(timed, budget);
                starts.retain(|wall| instant_of_wall(rules, *wall) != instant);
            }
        }
    }
    starts.sort_unstable();
    starts.dedup();
    starts
}
