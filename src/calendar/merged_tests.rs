//! The merged agenda: two files in one local order, a day's list with its
//! all-day events first, an event that crosses midnight on both of its days,
//! the days of a month that hold anything, and the next timed event after a
//! day.

// -- Crate Imports --
use super::agenda::{AgendaEvent, EventFlags, FileAgenda, Occurrence};
use super::civil::{CivilDate, WallTime};
use super::merged::MergedAgenda;
use super::report::PrivateText;

fn date(day: u8) -> CivilDate {
    CivilDate::new(2026, 10, day).expect("a date")
}

fn event(summary: &str, all_day: bool) -> AgendaEvent {
    AgendaEvent {
        uid: None,
        summary: PrivateText::new(summary.to_owned()),
        location: PrivateText::default(),
        description: PrivateText::default(),
        all_day,
        flags: EventFlags::default(),
    }
}

/// An instance of event `event` from `day` at `hour` for `hours`, in UTC.
fn at(event: usize, day: u8, hour: u32, hours: u32, all_day: bool) -> Occurrence {
    let start = WallTime {
        date: date(day),
        second: hour * 3600,
    };
    let end = WallTime::from_wall_seconds(start.wall_seconds() + i64::from(hours) * 3600)
        .expect("a time");
    Occurrence {
        event,
        start: start.wall_seconds(),
        end: end.wall_seconds(),
        local_start: start,
        local_end: end,
        all_day,
    }
}

fn agendas() -> (FileAgenda, FileAgenda) {
    let work = FileAgenda {
        events: vec![event("Standup", false), event("Release week", true)],
        occurrences: vec![at(0, 12, 9, 1, false), at(1, 12, 0, 24, true), at(0, 13, 9, 1, false)],
        ..FileAgenda::default()
    };
    let home = FileAgenda {
        events: vec![event("Night shift", false), event("Dentist", false)],
        occurrences: vec![at(0, 12, 22, 4, false), at(1, 12, 8, 1, false)],
        ..FileAgenda::default()
    };
    (work, home)
}

fn summaries(items: &[super::merged::AgendaItem<'_>]) -> Vec<String> {
    items
        .iter()
        .map(|item| item.event.summary.as_str().to_owned())
        .collect()
}

#[test]
fn a_day_lists_both_files_with_its_all_day_events_first() {
    let (work, home) = agendas();
    let merged = MergedAgenda::merge(&[&work, &home]);
    assert_eq!(
        summaries(&merged.on_day(date(12))),
        ["Release week", "Dentist", "Standup", "Night shift"]
    );
    assert_eq!(summaries(&merged.on_day(date(13))), ["Night shift", "Standup"]);
    assert!(merged.on_day(date(14)).is_empty());
}

#[test]
fn a_month_knows_its_busy_days_and_the_next_event_after_a_day() {
    let (work, home) = agendas();
    let merged = MergedAgenda::merge(&[&work, &home]);
    let days = [date(11), date(12), date(13), date(14)];
    assert_eq!(merged.busy_days(&days), [false, true, true, false]);
    let next = merged.next_after(date(11)).expect("an event");
    assert_eq!(next.event.summary.as_str(), "Dentist");
    let after = merged.next_after(date(12)).expect("an event");
    assert_eq!(after.event.summary.as_str(), "Standup");
    assert!(merged.next_after(date(13)).is_none());
}

#[test]
fn an_all_day_event_ends_where_its_day_ends() {
    let file = FileAgenda {
        events: vec![event("Holiday", true)],
        occurrences: vec![at(0, 15, 0, 24, true)],
        ..FileAgenda::default()
    };
    let merged = MergedAgenda::merge(&[&file]);
    assert_eq!(merged.busy_days(&[date(14), date(15), date(16)]), [false, true, false]);
    assert!(merged.next_after(date(14)).is_none(), "an all-day event is not timed");
}

#[test]
fn a_moment_long_event_at_midnight_belongs_to_the_day_it_opens() {
    let agenda = FileAgenda {
        events: vec![event("Reminder", false)],
        occurrences: vec![at(0, 13, 0, 0, false)],
        ..FileAgenda::default()
    };
    let merged = MergedAgenda::merge(&[&agenda]);
    assert_eq!(summaries(&merged.on_day(date(13))), ["Reminder"]);
    assert!(merged.on_day(date(12)).is_empty(), "never the day before");
}
