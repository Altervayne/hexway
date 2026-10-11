//! An event while its properties arrive: the first of each single property
//! kept, text unescaped, cleaned and cut to its limit, extra and excluded
//! dates capped, and a record made at its `END` only when it has a start.

// -- Crate Imports --
use super::content_line::{ContentLine, cleaned_text, unescape_text};
use super::records::{EventEnd, EventRecord};
use super::values::{DateValue, parse_date_value, parse_duration};
use crate::calendar::report::{PrivateText, ReadReport, Skip};

/// `EXDATE` and `RDATE` values kept per event, each.
pub const DATE_CAP: usize = 10_000;

const SUMMARY_LIMIT: usize = 256;
const LOCATION_LIMIT: usize = 128;
const DESCRIPTION_LIMIT: usize = 512;
const UID_LIMIT: usize = 256;

/// The text of a text value, unescaped, cleaned and cut to `limit`.
pub fn text_value(value: &str, limit: usize) -> PrivateText {
    PrivateText::new(cleaned_text(&unescape_text(value), limit))
}

#[derive(Default)]
pub struct EventDraft {
    uid: Option<PrivateText>,
    summary: Option<PrivateText>,
    location: Option<PrivateText>,
    description: Option<PrivateText>,
    start: Option<DateValue>,
    end: Option<EventEnd>,
    cancelled: bool,
    rule: Option<(String, usize)>,
    extra_dates: Vec<DateValue>,
    excluded_dates: Vec<DateValue>,
    replaces: Option<DateValue>,
}

impl EventDraft {
    /// Take one property, on `line`, noting what does not read.
    pub fn apply(&mut self, property: &ContentLine, line: usize, report: &mut ReadReport) {
        let value = property.value.as_str();
        match property.name.as_str() {
            "DTSTART" | "DTEND" | "RECURRENCE-ID" => {
                let Some(date) = parse_date_value(property, value) else {
                    report.note(Skip::BadValue, line);
                    return;
                };
                match property.name.as_str() {
                    "DTSTART" => {
                        self.start.get_or_insert(date);
                    }
                    "DTEND" => {
                        self.end.get_or_insert(EventEnd::At(date));
                    }
                    _ => {
                        let future = property
                            .param("RANGE")
                            .is_some_and(|range| range.eq_ignore_ascii_case("THISANDFUTURE"));
                        if future {
                            report.note(Skip::ThisAndFuture, line);
                        }
                        self.replaces.get_or_insert(date);
                    }
                }
            }
            "DURATION" => match parse_duration(value) {
                Some(seconds) => {
                    self.end.get_or_insert(EventEnd::Lasting(seconds));
                }
                None => report.note(Skip::BadValue, line),
            },
            "SUMMARY" => {
                self.summary.get_or_insert_with(|| text_value(value, SUMMARY_LIMIT));
            }
            "LOCATION" => {
                self.location.get_or_insert_with(|| text_value(value, LOCATION_LIMIT));
            }
            "DESCRIPTION" => {
                self.description.get_or_insert_with(|| text_value(value, DESCRIPTION_LIMIT));
            }
            "STATUS" => self.cancelled |= value.trim().eq_ignore_ascii_case("CANCELLED"),
            "UID" => {
                self.uid.get_or_insert_with(|| text_value(value, UID_LIMIT));
            }
            "RRULE" if self.rule.is_none() => self.rule = Some((value.to_owned(), line)),
            "RRULE" => report.note(Skip::SecondRule, line),
            "RDATE" | "EXDATE" => self.take_dates(property, line, report),
            _ => {}
        }
    }

    /// An `RDATE` or `EXDATE` list, up to the cap; a `PERIOD` is skipped.
    fn take_dates(&mut self, property: &ContentLine, line: usize, report: &mut ReadReport) {
        let extra = property.name == "RDATE";
        let dates = if extra {
            &mut self.extra_dates
        } else {
            &mut self.excluded_dates
        };
        for item in property.value.split(',').filter(|item| !item.trim().is_empty()) {
            if dates.len() >= DATE_CAP {
                report.note(Skip::TooManyDates, line);
                break;
            }
            if extra && item.contains('/') {
                report.note(Skip::PeriodDate, line);
                continue;
            }
            match parse_date_value(property, item) {
                Some(date) => dates.push(date),
                None => report.note(Skip::BadValue, line),
            }
        }
    }

    /// The event its `BEGIN` on `line` opened, when it has a start.
    pub fn into_record(self, line: usize) -> Option<EventRecord> {
        Some(EventRecord {
            line,
            uid: self.uid,
            summary: self.summary.unwrap_or_default(),
            location: self.location.unwrap_or_default(),
            description: self.description.unwrap_or_default(),
            start: self.start?,
            end: self.end,
            cancelled: self.cancelled,
            rule: self.rule,
            extra_dates: self.extra_dates,
            excluded_dates: self.excluded_dates,
            replaces: self.replaces,
        })
    }
}
