//! The component walk on hand-written files: what is kept, what is skipped
//! and counted, and where a file cut short is caught.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::{DateValue, EventEnd, ParsedCalendar, read_calendar};
use crate::calendar::budget::Budget;
use crate::calendar::report::Skip;
use crate::calendar::test_support::StoppedClock;

fn read(text: &str) -> ParsedCalendar {
    let mut budget = Budget::new(&StoppedClock, Duration::from_secs(2));
    read_calendar(text.replace('\n', "\r\n").as_bytes(), &mut budget)
}

fn calendar(body: &str) -> String {
    format!("BEGIN:VCALENDAR\nVERSION:2.0\n{body}END:VCALENDAR\n")
}

#[test]
fn an_event_keeps_its_words_and_dates_and_nothing_it_does_not_show() {
    let parsed = read(&calendar(
        "X-WR-CALNAME:Work\n\
         BEGIN:VEVENT\n\
         UID:standup@corridor\n\
         DTSTART;TZID=Europe/Paris:20261005T093000\n\
         DURATION:PT15M\n\
         SUMMARY:Standup\\, {name} room\n\
         LOCATION:Room 4\n\
         DESCRIPTION:Line one\\nhttps://example.test/join\n\
         ATTENDEE;CN=Someone:mailto:someone@example.test\n\
         BEGIN:VALARM\nTRIGGER:-PT5M\nEND:VALARM\n\
         END:VEVENT\n",
    ));
    assert!(parsed.complete && parsed.report.is_clean(), "{:?}", parsed.report);
    assert_eq!(parsed.name.as_ref().map(|name| name.as_str()), Some("Work"));
    let event = &parsed.events[0];
    assert_eq!(event.summary.as_str(), "Standup, {name} room");
    assert_eq!(event.location.as_str(), "Room 4");
    assert_eq!(event.description.as_str(), "Line one\nhttps://example.test/join");
    assert!(matches!(&event.start, DateValue::Zoned { zone, .. } if zone == "Europe/Paris"));
    assert_eq!(event.end, Some(EventEnd::Lasting(900)));
    assert_eq!(event.uid.as_ref().map(|uid| uid.as_str()), Some("standup@corridor"));
}

#[test]
fn other_components_are_skipped_whole_and_every_calendar_is_read() {
    let text = format!(
        "{}{}",
        calendar(
            "BEGIN:VTODO\nDTSTART:20261005\nSUMMARY:Not an event\nEND:VTODO\n\
             BEGIN:VEVENT\nDTSTART:20261005\nSUMMARY:One\nEND:VEVENT\n"
        ),
        calendar("BEGIN:VEVENT\nDTSTART:20261006\nSUMMARY:Two\nEND:VEVENT\n")
    );
    let parsed = read(&text);
    let summaries: Vec<&str> = parsed.events.iter().map(|event| event.summary.as_str()).collect();
    assert_eq!(summaries, ["One", "Two"]);
    assert!(parsed.complete);
}

#[test]
fn a_mismatched_end_closes_back_to_its_match_and_drops_what_was_left_open() {
    let parsed = read(&calendar(
        "BEGIN:VEVENT\nDTSTART:20261005\nSUMMARY:Kept\nEND:VEVENT\n\
         BEGIN:VEVENT\nDTSTART:20261006\nSUMMARY:Never closed\n\
         END:VTODO\n",
    ));
    assert_eq!(parsed.events.len(), 1);
    assert_eq!(parsed.report.count(Skip::StrayEnd), 1);
    assert_eq!(parsed.report.count(Skip::OpenAtEnd), 1);
    assert!(parsed.complete, "the calendar itself closed");
}

#[test]
fn a_file_cut_inside_an_event_is_not_complete() {
    let parsed = read("BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20261005\nSUMMARY:Half");
    assert!(!parsed.complete);
    assert!(parsed.events.is_empty());
    assert_eq!(parsed.report.count(Skip::OpenAtEnd), 2);
}

#[test]
fn nesting_past_the_cap_skips_to_the_matching_end() {
    let mut body = String::new();
    for _ in 0..9 {
        body.push_str("BEGIN:X-DEEP\n");
    }
    body.push_str("BEGIN:VEVENT\nDTSTART:20261005\nEND:VEVENT\n");
    for _ in 0..9 {
        body.push_str("END:X-DEEP\n");
    }
    body.push_str("BEGIN:VEVENT\nDTSTART:20261007\nSUMMARY:After\nEND:VEVENT\n");
    let parsed = read(&calendar(&body));
    assert_eq!(parsed.report.count(Skip::TooDeep), 1);
    assert_eq!(parsed.events.len(), 1);
    assert_eq!(parsed.events[0].summary.as_str(), "After");
    assert!(parsed.complete);
}

#[test]
fn bad_lines_cost_only_their_own_property() {
    let parsed = read(&calendar(
        "BEGIN:VEVENT\n\
         this line has no colon\n\
         DTSTART:20260230\n\
         DTSTART:20261005T100000Z\n\
         RRULE:FREQ=DAILY\n\
         RRULE:FREQ=WEEKLY\n\
         RDATE;VALUE=PERIOD:20261010T100000Z/PT1H\n\
         RECURRENCE-ID;RANGE=THISANDFUTURE:20261005T100000Z\n\
         SUMMARY:Survivor\n\
         END:VEVENT\n\
         BEGIN:VEVENT\nSUMMARY:No start\nEND:VEVENT\n",
    ));
    assert_eq!(parsed.events.len(), 1);
    let report = &parsed.report;
    assert_eq!(report.count(Skip::NoColon), 1);
    assert_eq!(report.count(Skip::BadValue), 1);
    assert_eq!(report.first_line(Skip::BadValue), Some(5));
    assert_eq!(report.count(Skip::SecondRule), 1);
    assert_eq!(report.count(Skip::PeriodDate), 1);
    assert_eq!(report.count(Skip::ThisAndFuture), 1);
    assert_eq!(report.count(Skip::NoStart), 1);
    let event = &parsed.events[0];
    assert_eq!(event.rule.as_ref().map(|(rule, _)| rule.as_str()), Some("FREQ=DAILY"));
    assert!(event.replaces.is_some());
}

#[test]
fn a_timezone_block_keeps_its_parts() {
    let parsed = read(&calendar(
        "BEGIN:VTIMEZONE\nTZID:Custom\n\
         BEGIN:STANDARD\nDTSTART:19961027T030000\nTZOFFSETFROM:+0200\nTZOFFSETTO:+0100\n\
         RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\nEND:STANDARD\n\
         BEGIN:DAYLIGHT\nDTSTART:19810329T020000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0200\n\
         RDATE:19810329T020000,19820328T020000\nEND:DAYLIGHT\n\
         END:VTIMEZONE\n",
    ));
    let zone = &parsed.zones[0];
    assert_eq!(zone.id, "Custom");
    assert_eq!(zone.observances.len(), 2);
    assert_eq!(zone.observances[0].offset_to, Some(3600));
    assert_eq!(zone.observances[1].extra_onsets.len(), 2);
}

#[test]
fn the_property_and_date_caps_hold() {
    let mut body = String::from("BEGIN:VEVENT\nDTSTART:20261005\n");
    for _ in 0..1000 {
        body.push_str("X-FILLER:x\n");
    }
    body.push_str("SUMMARY:Too late\nEND:VEVENT\n");
    let parsed = read(&calendar(&body));
    assert_eq!(parsed.report.count(Skip::TooManyProperties), 2);
    assert!(parsed.events[0].summary.is_empty());
    let dates: Vec<String> = (0..10_001).map(|_| "20261005".to_owned()).collect();
    let parsed = read(&calendar(&format!(
        "BEGIN:VEVENT\nDTSTART:20261005\nEXDATE;VALUE=DATE:{}\nEND:VEVENT\n",
        dates.join(",")
    )));
    assert_eq!(parsed.events[0].excluded_dates.len(), 10_000);
    assert_eq!(parsed.report.count(Skip::TooManyDates), 1);
}
