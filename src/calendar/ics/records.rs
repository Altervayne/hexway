//! What the reader keeps of a file: its events, its zones and its name, as
//! written, before any repeat is expanded. Only the properties an agenda
//! shows or needs are kept; attendees, organizers, attachments, links and
//! alarms are never held in memory at all.

// -- Crate Imports --
use super::values::DateValue;
use crate::calendar::report::{PrivateText, ReadReport};

/// How an event's end is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventEnd {
    At(DateValue),
    /// A `DURATION`, in seconds.
    Lasting(i64),
}

/// One `VEVENT` as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventRecord {
    /// The line its `BEGIN` is on.
    pub line: usize,
    pub uid: Option<PrivateText>,
    pub summary: PrivateText,
    pub location: PrivateText,
    pub description: PrivateText,
    pub start: DateValue,
    pub end: Option<EventEnd>,
    /// `STATUS:CANCELLED`.
    pub cancelled: bool,
    /// The first `RRULE`'s value and its line.
    pub rule: Option<(String, usize)>,
    pub extra_dates: Vec<DateValue>,
    pub excluded_dates: Vec<DateValue>,
    /// The original start of the instance this event replaces.
    pub replaces: Option<DateValue>,
}

/// One `STANDARD` or `DAYLIGHT` part of a `VTIMEZONE`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObservanceRecord {
    /// Its first onset, a wall time in the offset it changes from.
    pub start: Option<i64>,
    pub offset_from: Option<i32>,
    pub offset_to: Option<i32>,
    pub rule: Option<String>,
    /// Further onsets, wall times as `start` is.
    pub extra_onsets: Vec<i64>,
}

/// One `VTIMEZONE` as written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ZoneRecord {
    pub id: String,
    pub observances: Vec<ObservanceRecord>,
}

/// A file read, before expansion.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedCalendar {
    /// `X-WR-CALNAME`, the name the file gives itself.
    pub name: Option<PrivateText>,
    pub events: Vec<EventRecord>,
    pub zones: Vec<ZoneRecord>,
    pub report: ReadReport,
    /// Every component the file opened, it closed: a file cut short while
    /// being written is not complete.
    pub complete: bool,
    /// The read ran out of time before the end of the file.
    pub out_of_time: bool,
}
