//! The component walk: `VCALENDAR`s, the `VEVENT`s and `VTIMEZONE`s inside
//! them, everything else skipped whole by depth. Every cap holds here, as
//! lines arrive: nesting, events, properties per component, dates per event,
//! and the time budget. A cap costs only what passes it; a bad line costs
//! only its property.

// -- Crate Imports --
use super::content_line::{ContentLine, parse_content_line};
use super::event_draft::{DATE_CAP, EventDraft, text_value};
use super::records::{ObservanceRecord, ParsedCalendar, ZoneRecord};
use super::unfold::{LogicalLines, without_mark};
use super::values::{parse_date_time, parse_offset};
use crate::calendar::budget::Budget;
use crate::calendar::report::Skip;

pub const DEPTH_CAP: usize = 8;
pub const EVENT_CAP: usize = 20_000;
pub const PROPERTY_CAP: usize = 1000;

const NAME_LIMIT: usize = 128;

enum Open {
    Calendar,
    Event(Box<EventDraft>),
    Zone(ZoneRecord),
    Observance(ObservanceRecord),
    Other,
}

struct Frame {
    name: String,
    open: Open,
    properties: usize,
    line: usize,
}

/// Read a calendar file's bytes.
pub fn read_calendar(bytes: &[u8], budget: &mut Budget<'_>) -> ParsedCalendar {
    let text = without_mark(bytes);
    let mut parsed = ParsedCalendar::default();
    let mut stack: Vec<Frame> = Vec::new();
    // How deep inside a component skipped for nesting too deep.
    let mut skipping = 0usize;
    for line in LogicalLines::new(&text) {
        if !budget.step() {
            parsed.out_of_time = true;
            break;
        }
        let number = line.number;
        if line.too_long {
            parsed.report.note(Skip::LongLine, number);
            continue;
        }
        let text = String::from_utf8_lossy(&line.bytes);
        let Some(property) = parse_content_line(&text) else {
            if !text.trim().is_empty() {
                parsed.report.note(Skip::NoColon, number);
            }
            continue;
        };
        match property.name.as_str() {
            "BEGIN" if skipping > 0 => skipping += 1,
            "END" if skipping > 0 => skipping -= 1,
            _ if skipping > 0 => {}
            "BEGIN" => {
                if stack.len() >= DEPTH_CAP {
                    parsed.report.note(Skip::TooDeep, number);
                    skipping = 1;
                    continue;
                }
                let name = property.value.trim().to_ascii_uppercase();
                let open = opened(&stack, &name, &mut parsed, number);
                stack.push(Frame {
                    name,
                    open,
                    properties: 0,
                    line: number,
                });
            }
            "END" => {
                let name = property.value.trim().to_ascii_uppercase();
                let Some(at) = stack.iter().rposition(|frame| frame.name == name) else {
                    parsed.report.note(Skip::StrayEnd, number);
                    continue;
                };
                // Components opened inside it and never closed are dropped.
                for frame in stack.drain(at + 1..) {
                    parsed.report.note(Skip::OpenAtEnd, frame.line);
                }
                if let Some(frame) = stack.pop() {
                    close(frame, stack.last_mut(), &mut parsed);
                }
            }
            _ => {
                let Some(frame) = stack.last_mut() else {
                    continue;
                };
                frame.properties += 1;
                if frame.properties > PROPERTY_CAP {
                    parsed.report.note(Skip::TooManyProperties, number);
                    continue;
                }
                apply(frame, &property, number, &mut parsed);
            }
        }
    }
    for frame in &stack {
        parsed.report.note(Skip::OpenAtEnd, frame.line);
    }
    parsed.complete = stack.is_empty() && skipping == 0 && !parsed.out_of_time;
    parsed
}

/// What a `BEGIN` of `name` opens inside `stack`.
fn opened(stack: &[Frame], name: &str, parsed: &mut ParsedCalendar, line: usize) -> Open {
    match (stack.last().map(|frame| &frame.open), name) {
        (None, "VCALENDAR") => Open::Calendar,
        (Some(Open::Calendar), "VEVENT") if parsed.events.len() < EVENT_CAP => {
            Open::Event(Box::default())
        }
        (Some(Open::Calendar), "VEVENT") => {
            parsed.report.note(Skip::TooManyEvents, line);
            Open::Other
        }
        (Some(Open::Calendar), "VTIMEZONE") => Open::Zone(ZoneRecord::default()),
        (Some(Open::Zone(_)), "STANDARD" | "DAYLIGHT") => {
            Open::Observance(ObservanceRecord::default())
        }
        _ => Open::Other,
    }
}

/// Keep what a closed component made.
fn close(frame: Frame, parent: Option<&mut Frame>, parsed: &mut ParsedCalendar) {
    match frame.open {
        Open::Event(draft) => match draft.into_record(frame.line) {
            Some(record) => parsed.events.push(record),
            None => parsed.report.note(Skip::NoStart, frame.line),
        },
        Open::Observance(observance) => {
            if let Some(Frame {
                open: Open::Zone(zone),
                ..
            }) = parent
            {
                zone.observances.push(observance);
            }
        }
        Open::Zone(zone) if !zone.id.is_empty() => parsed.zones.push(zone),
        Open::Zone(_) | Open::Calendar | Open::Other => {}
    }
}

/// Take one property into the component it sits in.
fn apply(frame: &mut Frame, property: &ContentLine, line: usize, parsed: &mut ParsedCalendar) {
    let report = &mut parsed.report;
    let value = property.value.as_str();
    match &mut frame.open {
        Open::Calendar if property.name == "X-WR-CALNAME" => {
            parsed.name.get_or_insert_with(|| text_value(value, NAME_LIMIT));
        }
        Open::Event(draft) => draft.apply(property, line, report),
        Open::Zone(zone) if property.name == "TZID" => {
            if zone.id.is_empty() {
                zone.id = value.trim().to_owned();
            }
        }
        Open::Observance(observance) => match property.name.as_str() {
            "DTSTART" => match parse_date_time(value.trim()) {
                Some((wall, _)) => {
                    observance.start.get_or_insert(wall.wall_seconds());
                }
                None => report.note(Skip::BadValue, line),
            },
            "TZOFFSETFROM" | "TZOFFSETTO" => match parse_offset(value) {
                Some(offset) if property.name == "TZOFFSETFROM" => {
                    observance.offset_from.get_or_insert(offset);
                }
                Some(offset) => {
                    observance.offset_to.get_or_insert(offset);
                }
                None => report.note(Skip::BadValue, line),
            },
            "RRULE" => {
                observance.rule.get_or_insert_with(|| value.to_owned());
            }
            "RDATE" => {
                for item in value.split(',').take(DATE_CAP) {
                    match parse_date_time(item.trim()) {
                        Some((wall, _)) => observance.extra_onsets.push(wall.wall_seconds()),
                        None => report.note(Skip::BadValue, line),
                    }
                }
            }
            _ => {}
        },
        Open::Calendar | Open::Zone(_) | Open::Other => {}
    }
}
