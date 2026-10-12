//! A read file's events expanded into the instances a window of days needs.
//! Repeats step in the event's own wall time, so a weekly 09:00 Paris
//! meeting stays 09:00 in Paris across a summer-time change; each instance
//! is then placed as an instant and as a local wall time, so a countdown
//! subtracts instants and crosses a change correctly. An instance holds its
//! event's index, never a copy of its words.

// -- Crate Imports --
use super::budget::Budget;
use super::civil::{CivilDate, SECONDS_PER_DAY, WallTime};
use super::ics::{EventEnd, EventRecord, ParsedCalendar};
use super::instances::{Suppressed, event_starts, suppressions};
use super::report::{PrivateText, ReadReport, Skip};
use super::reader_time::instant_of_wall;
use super::zone::{ZoneProvider, wall_of_instant};
use super::zone_book::{ZoneBook, wall_of};

/// The instances a read keeps at most, the latest dropped first.
pub const OCCURRENCE_CAP: usize = 50_000;

/// The longest an event lasts; a longer one is cut to it.
const LONGEST_EVENT: i64 = 366 * SECONDS_PER_DAY;

/// The local days an agenda covers, both ends included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub first: CivilDate,
    pub last: CivilDate,
}

impl Window {
    /// A month back and a little more than a year ahead of `today`.
    pub fn around(today: CivilDate) -> Option<Window> {
        Some(Window {
            first: today.add_days(-31)?,
            last: today.add_days(400)?,
        })
    }

    /// Whether `date` lies in it.
    pub fn contains(self, date: CivilDate) -> bool {
        self.first <= date && date <= self.last
    }

    /// The wall times of its first midnight and of the midnight after it.
    fn walls(self) -> (i64, i64) {
        let first = self.first.day_number() * SECONDS_PER_DAY;
        (first, (self.last.day_number() + 1) * SECONDS_PER_DAY)
    }
}

/// What about an event is not as the file says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventFlags {
    /// Its zone is known to nothing: shown in the local zone.
    pub zone_unknown: bool,
    /// It repeats in a way Hexway cannot read: shown once.
    pub repeat_unread: bool,
    /// Its repeat took more steps than allowed: its instances are dropped.
    pub repeat_dropped: bool,
}

/// An event's words and how it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgendaEvent {
    /// Its `UID`, when the file gives one.
    pub uid: Option<PrivateText>,
    pub summary: PrivateText,
    pub location: PrivateText,
    pub description: PrivateText,
    pub all_day: bool,
    pub flags: EventFlags,
}

/// One instance of an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Occurrence {
    /// Into the agenda's events.
    pub event: usize,
    /// Instants, in seconds since 1970 UTC; an all-day event's are its local
    /// midnights.
    pub start: i64,
    pub end: i64,
    pub local_start: WallTime,
    pub local_end: WallTime,
    pub all_day: bool,
}

/// One file's events and instances in a window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileAgenda {
    pub name: Option<PrivateText>,
    pub events: Vec<AgendaEvent>,
    pub occurrences: Vec<Occurrence>,
    pub report: ReadReport,
    /// Expanding ran out of the read's time.
    pub out_of_time: bool,
}

/// `parsed`'s instances within `window`, zones from `zones`.
pub fn expand_calendar(
    parsed: &ParsedCalendar,
    zones: &dyn ZoneProvider,
    window: Window,
    budget: &mut Budget<'_>,
) -> FileAgenda {
    let mut book = ZoneBook::new(zones, &parsed.zones);
    let mut agenda = FileAgenda {
        name: parsed.name.clone(),
        report: parsed.report.clone(),
        ..FileAgenda::default()
    };
    let suppressed = suppressions(&parsed.events, &mut book, budget);
    let (first_wall, end_wall) = window.walls();
    let local = std::rc::Rc::clone(&book.local);
    let window_start = instant_of_wall(local.as_ref(), first_wall);
    let window_end = instant_of_wall(local.as_ref(), end_wall);
    for (index, record) in parsed.events.iter().enumerate() {
        if budget.is_spent() {
            agenda.out_of_time = true;
            break;
        }
        let all_day = record.start.is_date();
        let (rules, zone_unknown) = book.rules_for(&record.start, budget);
        let mut flags = EventFlags {
            zone_unknown,
            ..EventFlags::default()
        };
        if zone_unknown {
            agenda.report.note(Skip::UnknownZone, record.line);
        }
        let length = event_length(record, &mut book, budget);
        let cancelled = record.cancelled;
        let starts = if cancelled {
            Vec::new()
        } else {
            let span = (first_wall - length - 2 * SECONDS_PER_DAY, end_wall + 2 * SECONDS_PER_DAY);
            event_starts(record, rules.as_ref(), span, &mut book, budget, &mut flags)
        };
        if flags.repeat_unread {
            agenda.report.note(Skip::UnreadRule, record.line);
        }
        if flags.repeat_dropped {
            agenda.report.note(Skip::TooManySteps, record.line);
        }
        for wall in starts {
            let (start, end) = if all_day {
                let start = instant_of_wall(local.as_ref(), wall);
                (start, instant_of_wall(local.as_ref(), wall + length))
            } else {
                let start = instant_of_wall(rules.as_ref(), wall);
                (start, start + length)
            };
            let original = Suppressed {
                master: index,
                day: wall.div_euclid(SECONDS_PER_DAY),
                instant: start,
            };
            if suppressed.iter().any(|entry| entry.covers(&original)) {
                continue;
            }
            let inside = start < window_end && (end > window_start || start >= window_start);
            let local_walls = if all_day {
                (WallTime::from_wall_seconds(wall), WallTime::from_wall_seconds(wall + length))
            } else {
                (
                    WallTime::from_wall_seconds(wall_of_instant(local.as_ref(), start)),
                    WallTime::from_wall_seconds(wall_of_instant(local.as_ref(), end)),
                )
            };
            if let (true, (Some(local_start), Some(local_end))) = (inside, local_walls) {
                agenda.occurrences.push(Occurrence {
                    event: index,
                    start,
                    end,
                    local_start,
                    local_end,
                    all_day,
                });
            }
        }
        if agenda.occurrences.len() > OCCURRENCE_CAP * 2 {
            keep_earliest(&mut agenda);
        }
        agenda.events.push(AgendaEvent {
            uid: record.uid.clone(),
            summary: record.summary.clone(),
            location: record.location.clone(),
            description: record.description.clone(),
            all_day,
            flags,
        });
    }
    agenda.out_of_time |= budget.is_spent();
    keep_earliest(&mut agenda);
    agenda
}

/// Sort the instances and drop the latest past the cap, counting them.
fn keep_earliest(agenda: &mut FileAgenda) {
    agenda
        .occurrences
        .sort_unstable_by_key(|occurrence| (occurrence.start, occurrence.event));
    for _ in OCCURRENCE_CAP..agenda.occurrences.len() {
        agenda.report.note(Skip::TooManyOccurrences, 0);
    }
    agenda.occurrences.truncate(OCCURRENCE_CAP);
}

/// How long `record` lasts: whole days as wall seconds for an all-day event
/// (one day when no end reads), elapsed seconds otherwise (none when no end
/// reads). An end at or before the start reads the same way, and a length
/// over a year is cut to one.
fn event_length(record: &EventRecord, book: &mut ZoneBook<'_>, budget: &mut Budget<'_>) -> i64 {
    let start_wall = wall_of(&record.start);
    let length = if record.start.is_date() {
        let days = match &record.end {
            Some(EventEnd::At(end)) => (wall_of(end) - start_wall).div_euclid(SECONDS_PER_DAY),
            Some(EventEnd::Lasting(seconds)) => seconds.div_euclid(SECONDS_PER_DAY),
            None => 1,
        };
        days.max(1) * SECONDS_PER_DAY
    } else {
        let start = book.instant(&record.start, budget);
        match &record.end {
            Some(EventEnd::At(end)) => book.instant(end, budget) - start,
            Some(EventEnd::Lasting(seconds)) => *seconds,
            None => 0,
        }
        .max(0)
    };
    length.min(LONGEST_EVENT)
}
