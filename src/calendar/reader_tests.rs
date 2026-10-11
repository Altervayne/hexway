//! Files read and expanded the whole way: the four kinds of time against
//! fixed zones, summer-time changes in the event's zone and in the viewer's,
//! the zone order (Windows' data before a file's stale block), exceptions and
//! overrides, the window's edges, and what `Debug` may print.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::agenda::{FileAgenda, Window, expand_calendar};
use super::budget::Budget;
use super::civil::CivilDate;
use super::ics::read_calendar;
use super::report::Skip;
use super::test_support::{FakeZones, StoppedClock};

/// `body`'s events, wrapped in a calendar, read and expanded around
/// `today` with `local` as the PC's zone.
fn expanded(body: &str, local: &'static str, today: (i32, u8, u8)) -> FileAgenda {
    let text = format!("BEGIN:VCALENDAR\nVERSION:2.0\n{body}END:VCALENDAR\n");
    let mut budget = Budget::new(&StoppedClock, Duration::from_secs(2));
    let parsed = read_calendar(text.replace('\n', "\r\n").as_bytes(), &mut budget);
    let today = CivilDate::new(today.0, today.1, today.2).expect("a date");
    let window = Window::around(today).expect("a window");
    expand_calendar(&parsed, &FakeZones { local }, window, &mut budget)
}

/// Each instance's local start, and its event's summary.
fn shown(agenda: &FileAgenda) -> Vec<String> {
    agenda
        .occurrences
        .iter()
        .map(|occurrence| {
            let start = occurrence.local_start;
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02} {}",
                start.date.year,
                start.date.month,
                start.date.day,
                start.hour(),
                start.minute(),
                agenda.events[occurrence.event].summary.as_str()
            )
        })
        .collect()
}

fn event(lines: &str) -> String {
    format!("BEGIN:VEVENT\n{lines}\nEND:VEVENT\n")
}

#[test]
fn the_four_kinds_of_time_show_by_their_own_rule() {
    let body = [
        event("DTSTART:20261005T080000Z\nSUMMARY:utc"),
        event("DTSTART;TZID=Asia/Tokyo:20261005T170000\nSUMMARY:tokyo"),
        event("DTSTART:20261005T100000\nSUMMARY:floating"),
        event("DTSTART;VALUE=DATE:20261005\nSUMMARY:day"),
    ]
    .concat();
    let agenda = expanded(&body, "Europe/Paris", (2026, 10, 11));
    assert_eq!(
        shown(&agenda),
        [
            "2026-10-05 00:00 day",
            "2026-10-05 10:00 utc",
            "2026-10-05 10:00 tokyo",
            "2026-10-05 10:00 floating",
        ]
    );
    let day = agenda.occurrences.iter().find(|occurrence| occurrence.all_day).expect("one");
    assert_eq!(day.end - day.start, 86_400);
}

#[test]
fn a_zoned_weekly_meeting_keeps_its_hour_where_it_is_held() {
    let body = event(
        "DTSTART;TZID=Europe/Paris:20261019T090000\nRRULE:FREQ=WEEKLY;COUNT=3\nSUMMARY:sync",
    );
    // Paris leaves summer time on 25 October, New York on 1 November.
    let from_new_york = expanded(&body, "America/New_York", (2026, 10, 11));
    assert_eq!(
        shown(&from_new_york),
        ["2026-10-19 03:00 sync", "2026-10-26 04:00 sync", "2026-11-02 03:00 sync"]
    );
    let from_paris = expanded(&body, "Europe/Paris", (2026, 10, 11));
    assert!(shown(&from_paris).iter().all(|line| line.contains(" 09:00 ")));
}

#[test]
fn an_all_day_event_is_the_same_day_in_every_zone() {
    let body = event("DTSTART;VALUE=DATE:20261005\nDTEND;VALUE=DATE:20261007\nSUMMARY:trip");
    for local in ["Pacific/Honolulu", "Pacific/Kiritimati"] {
        let agenda = expanded(&body, local, (2026, 10, 11));
        assert_eq!(shown(&agenda), ["2026-10-05 00:00 trip"], "{local}");
        let end = agenda.occurrences[0].local_end.date;
        assert_eq!((end.month, end.day), (10, 7));
    }
}

#[test]
fn windows_data_wins_over_a_stale_block_and_a_block_serves_an_id_only_it_knows() {
    let stale_mexico = "BEGIN:VTIMEZONE\nTZID:America/Mexico_City\n\
         BEGIN:DAYLIGHT\nDTSTART:19960407T020000\nTZOFFSETFROM:-0600\nTZOFFSETTO:-0500\n\
         RRULE:FREQ=YEARLY;BYMONTH=4;BYDAY=1SU\nEND:DAYLIGHT\n\
         BEGIN:STANDARD\nDTSTART:19961027T020000\nTZOFFSETFROM:-0500\nTZOFFSETTO:-0600\n\
         RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\nEND:STANDARD\nEND:VTIMEZONE\n";
    let custom = stale_mexico.replace("America/Mexico_City", "Corridor Custom");
    let body = [
        stale_mexico.to_owned(),
        custom,
        event("DTSTART;TZID=America/Mexico_City:20260710T100000\nSUMMARY:mexico"),
        event("DTSTART;TZID=Corridor Custom:20260710T100000\nSUMMARY:custom"),
        event("DTSTART;TZID=/mozilla.org/20070129_1/Asia/Tokyo:20260710T180000\nSUMMARY:vendor"),
        event("DTSTART;TZID=Romance Standard Time:20260710T110000\nSUMMARY:windows"),
    ]
    .concat();
    let agenda = expanded(&body, "UTC", (2026, 7, 1));
    assert_eq!(
        shown(&agenda),
        [
            "2026-07-10 09:00 vendor",
            "2026-07-10 09:00 windows",
            "2026-07-10 15:00 custom",
            "2026-07-10 16:00 mexico",
        ]
    );
    assert!(agenda.report.is_clean());
}

#[test]
fn an_unknown_zone_shows_at_its_written_hour_flagged() {
    let agenda = expanded(
        &event("DTSTART;TZID=Mars/Olympus:20261005T100000\nSUMMARY:mars"),
        "Europe/Paris",
        (2026, 10, 11),
    );
    assert_eq!(shown(&agenda), ["2026-10-05 10:00 mars"]);
    assert!(agenda.events[0].flags.zone_unknown);
    assert_eq!(agenda.report.count(Skip::UnknownZone), 1);
}

#[test]
fn exceptions_and_overrides_replace_exactly_their_instances() {
    let body = [
        event(
            "UID:a\nDTSTART:20261005T100000Z\nRRULE:FREQ=DAILY;COUNT=5\n\
             EXDATE:20261008T100000Z\nSUMMARY:daily",
        ),
        event("UID:a\nRECURRENCE-ID:20261006T100000Z\nDTSTART:20261006T150000Z\nSUMMARY:moved"),
        event("UID:a\nRECURRENCE-ID:20261007T100000Z\nDTSTART:20261007T100000Z\nSTATUS:CANCELLED"),
        event("UID:a\nRECURRENCE-ID:20200101T100000Z\nDTSTART:20261020T100000Z\nSUMMARY:pulled in"),
        event("UID:orphan\nRECURRENCE-ID:20261001T100000Z\nDTSTART:20261012T100000Z\nSUMMARY:orphan"),
        event("UID:b\nDTSTART:20261013T100000Z\nSUMMARY:twin"),
        event("UID:b\nDTSTART:20261013T110000Z\nSUMMARY:twin"),
        event("UID:c\nDTSTART:20261014T100000Z\nRRULE:FREQ=DAILY\nSTATUS:CANCELLED\nSUMMARY:gone"),
    ]
    .concat();
    let agenda = expanded(&body, "UTC", (2026, 10, 11));
    assert_eq!(
        shown(&agenda),
        [
            "2026-10-05 10:00 daily",
            "2026-10-06 15:00 moved",
            "2026-10-09 10:00 daily",
            "2026-10-12 10:00 orphan",
            "2026-10-13 10:00 twin",
            "2026-10-13 11:00 twin",
            "2026-10-20 10:00 pulled in",
        ]
    );
}

#[test]
fn an_unread_rule_shows_its_first_instance_and_its_extra_dates() {
    let agenda = expanded(
        &event("DTSTART:20261005T100000Z\nRRULE:FREQ=HOURLY\nRDATE:20261009T100000Z\nSUMMARY:once"),
        "UTC",
        (2026, 10, 11),
    );
    assert_eq!(shown(&agenda), ["2026-10-05 10:00 once", "2026-10-09 10:00 once"]);
    assert!(agenda.events[0].flags.repeat_unread);
    assert_eq!(agenda.report.count(Skip::UnreadRule), 1);
}

#[test]
fn the_window_keeps_what_overlaps_it_and_nothing_further() {
    let body = [
        event("DTSTART;VALUE=DATE:20260901\nSUMMARY:too early"),
        event("DTSTART;VALUE=DATE:20260905\nDTEND;VALUE=DATE:20260913\nSUMMARY:still on"),
        event("DTSTART:20271115T100000Z\nSUMMARY:last day"),
        event("DTSTART:20271116T100000Z\nSUMMARY:too late"),
        event("DTSTART:20200101T100000Z\nRRULE:FREQ=YEARLY\nSUMMARY:new year"),
    ]
    .concat();
    let agenda = expanded(&body, "UTC", (2026, 10, 11));
    assert_eq!(
        shown(&agenda),
        ["2026-09-05 00:00 still on", "2027-01-01 10:00 new year", "2027-11-15 10:00 last day"]
    );
}

#[test]
fn debug_prints_no_word_from_the_file() {
    let marker = "Marker-Secret-4417";
    let agenda = expanded(
        &event(&format!(
            "UID:{marker}\nDTSTART:20261005T100000Z\nSUMMARY:{marker}\nLOCATION:{marker}\n\
             DESCRIPTION:{marker}"
        )),
        "UTC",
        (2026, 10, 11),
    );
    assert_eq!(agenda.occurrences.len(), 1);
    assert!(!format!("{agenda:?}").contains(marker));
}
