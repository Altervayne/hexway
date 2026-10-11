//! Files built to hurt: past every cap, repeats that never end or never
//! match, values out of range, a deep fold of broken UTF-8, a slowed clock,
//! and random damage to a good file. None may panic, hang or pass a cap,
//! and a hostile file never costs another file its events.

// -- Std Imports --
use std::cell::Cell;
use std::time::Duration;

// -- Crate Imports --
use super::agenda::{FileAgenda, OCCURRENCE_CAP, Window, expand_calendar};
use super::budget::Budget;
use super::civil::CivilDate;
use super::ics::{EVENT_CAP, ParsedCalendar, read_calendar};
use super::report::Skip;
use super::source::{CalendarFile, Fetched, FileIdentity, FileState};
use super::test_support::{FakeZones, SlowClock, StoppedClock};

fn window() -> Window {
    Window::around(CivilDate::new(2026, 10, 11).expect("a date")).expect("a window")
}

fn read(bytes: &[u8]) -> (ParsedCalendar, FileAgenda) {
    let mut budget = Budget::new(&StoppedClock, Duration::from_secs(2));
    let parsed = read_calendar(bytes, &mut budget);
    let agenda = expand_calendar(&parsed, &FakeZones { local: "UTC" }, window(), &mut budget);
    (parsed, agenda)
}

fn calendar(body: &str) -> Vec<u8> {
    format!("BEGIN:VCALENDAR\r\n{body}END:VCALENDAR\r\n").into_bytes()
}

#[test]
fn events_past_the_cap_are_counted_not_kept() {
    let body: String = (0..=EVENT_CAP)
        .map(|_| "BEGIN:VEVENT\r\nDTSTART:20261012T100000Z\r\nEND:VEVENT\r\n")
        .collect();
    let (parsed, agenda) = read(&calendar(&body));
    assert_eq!(parsed.events.len(), EVENT_CAP);
    assert_eq!(parsed.report.count(Skip::TooManyEvents), 1);
    assert_eq!(agenda.occurrences.len(), EVENT_CAP);
}

#[test]
fn repeats_that_never_end_or_never_match_stay_bounded() {
    let body = [
        "BEGIN:VEVENT\r\nDTSTART:19000101T090000Z\r\nRRULE:FREQ=DAILY;COUNT=100000\r\nEND:VEVENT\r\n",
        "BEGIN:VEVENT\r\nDTSTART:19000101T090000Z\r\nRRULE:FREQ=DAILY;BYMONTH=2;BYMONTHDAY=30;COUNT=5\r\nEND:VEVENT\r\n",
        "BEGIN:VEVENT\r\nDTSTART:20261012T090000Z\r\nRRULE:FREQ=DAILY;INTERVAL=0\r\nEND:VEVENT\r\n",
        "BEGIN:VEVENT\r\nDTSTART:20261012T090000Z\r\nRRULE:FREQ=MONTHLY;BYMONTHDAY=0\r\nEND:VEVENT\r\n",
        "BEGIN:VEVENT\r\nDTSTART:20261012T090000Z\r\nRRULE:FREQ=MONTHLY;BYDAY=MO;BYSETPOS=0\r\nEND:VEVENT\r\n",
        "BEGIN:VEVENT\r\nDTSTART:20261012T090000Z\r\nRRULE:FREQ=SECONDLY\r\nEND:VEVENT\r\n",
        "BEGIN:VEVENT\r\nDTSTART:20261012T090000Z\r\nDURATION:P99999999W\r\nEND:VEVENT\r\n",
        "BEGIN:VEVENT\r\nDTSTART:00000101T090000Z\r\nEND:VEVENT\r\n",
        "BEGIN:VEVENT\r\nDTSTART:99991231T090000Z\r\nEND:VEVENT\r\n",
    ]
    .concat();
    let (parsed, agenda) = read(&calendar(&body));
    assert_eq!(parsed.report.count(Skip::NoStart), 2, "years 0000 and 9999");
    assert_eq!(agenda.report.count(Skip::UnreadRule), 4);
    assert!(agenda.occurrences.len() <= OCCURRENCE_CAP);
    let long = agenda.occurrences.iter().map(|occurrence| occurrence.end - occurrence.start).max();
    assert!(long.is_some_and(|longest| longest <= 366 * 86_400));
}

#[test]
fn ten_thousand_and_one_exceptions_and_a_huge_line_are_capped() {
    let exceptions: Vec<String> = (0..10_001).map(|_| "20261012T090000Z".to_owned()).collect();
    let mut body = format!(
        "BEGIN:VEVENT\r\nDTSTART:20261012T090000Z\r\nEXDATE:{}\r\nEND:VEVENT\r\n",
        exceptions.join(",")
    );
    body.push_str("X-HUGE:");
    body.push_str(&"a".repeat(1024 * 1024));
    body.push_str("\r\n");
    let (parsed, _) = read(&calendar(&body));
    assert_eq!(parsed.report.count(Skip::TooManyDates), 1);
    assert_eq!(parsed.report.count(Skip::LongLine), 1);
}

#[test]
fn deep_nesting_and_broken_utf8_split_across_folds_cost_only_themselves() {
    let mut body = String::new();
    for _ in 0..1000 {
        body.push_str("BEGIN:X\r\n");
    }
    for _ in 0..1000 {
        body.push_str("END:X\r\n");
    }
    let mut bytes = calendar(&body);
    let tail = bytes.split_off(bytes.len() - "END:VCALENDAR\r\n".len());
    bytes.extend_from_slice(b"BEGIN:VEVENT\r\nDTSTART:20261012T090000Z\r\nSUMMARY:a\xF0\r\n \x9F");
    bytes.extend(std::iter::repeat_n(b"\r\n \xFF".iter().copied(), 5000).flatten());
    bytes.extend_from_slice(b"\r\nEND:VEVENT\r\n");
    bytes.extend_from_slice(&tail);
    let (parsed, agenda) = read(&bytes);
    assert!(parsed.complete);
    assert_eq!(parsed.report.count(Skip::TooDeep), 1);
    assert_eq!(agenda.occurrences.len(), 1);
    assert!(parsed.events[0].summary.as_str().starts_with('a'));
}

#[test]
fn a_slowed_clock_stops_the_read_as_too_slow() {
    let body: String = (0..5000)
        .map(|_| "BEGIN:VEVENT\r\nDTSTART:20261012T100000Z\r\nEND:VEVENT\r\n")
        .collect();
    let bytes = calendar(&body);
    let mut file = CalendarFile::default();
    let slow = || -> Box<dyn super::budget::Stopwatch> {
        Box::new(SlowClock {
            now: Cell::new(Duration::ZERO),
            tick: Duration::from_millis(700),
        })
    };
    let identity = FileIdentity {
        size: bytes.len() as u64,
        modified: None,
    };
    file.refresh(
        &mut || Fetched::Bytes(bytes.clone(), identity),
        &|_| {},
        &FakeZones { local: "UTC" },
        window(),
        &slow,
    );
    assert_eq!(file.state, FileState::TooSlow);
    assert!(file.agenda.is_none());
}

#[test]
fn random_damage_to_a_good_file_never_panics() {
    let good = calendar(
        "BEGIN:VTIMEZONE\r\nTZID:Z\r\nBEGIN:STANDARD\r\nDTSTART:19961027T030000\r\n\
         TZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\n\
         END:STANDARD\r\nEND:VTIMEZONE\r\n\
         BEGIN:VEVENT\r\nUID:x\r\nDTSTART;TZID=Z:20261005T100000\r\nDTEND;TZID=Z:20261005T110000\r\n\
         RRULE:FREQ=MONTHLY;BYDAY=-1FR;BYSETPOS=1;COUNT=20\r\nEXDATE;TZID=Z:20261030T100000\r\n\
         RDATE;VALUE=DATE:20261101\r\nSUMMARY:x\\, y\r\nEND:VEVENT\r\n\
         BEGIN:VEVENT\r\nUID:x\r\nRECURRENCE-ID;TZID=Z:20261127T100000\r\n\
         DTSTART;VALUE=DATE:20261128\r\nDURATION:P2D\r\nEND:VEVENT\r\n",
    );
    let mut seed: u64 = 0x5EED_CA1E_17DA_07E5;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..400 {
        let mut damaged = good.clone();
        for _ in 0..(next() % 8 + 1) {
            if damaged.is_empty() {
                break;
            }
            let at = (next() % damaged.len() as u64) as usize;
            match next() % 4 {
                0 => damaged[at] = (next() % 256) as u8,
                1 => {
                    damaged.remove(at);
                }
                2 => damaged.insert(at, b"\r\n :;,=\"\\T0123456789-"[(next() % 21) as usize]),
                _ => damaged.truncate(at),
            }
        }
        let (parsed, agenda) = read(&damaged);
        assert!(parsed.events.len() <= EVENT_CAP);
        assert!(agenda.occurrences.len() <= OCCURRENCE_CAP);
    }
}

#[test]
fn a_hostile_file_never_costs_another_its_events() {
    let hostile = calendar(
        "BEGIN:VEVENT\r\nDTSTART:19000101T000000Z\r\nRRULE:FREQ=DAILY;COUNT=100000;BYDAY=MO,TU,WE,TH,FR,SA,SU\r\nEND:VEVENT\r\n",
    );
    let good = calendar("BEGIN:VEVENT\r\nDTSTART:20261012T100000Z\r\nSUMMARY:ok\r\nEND:VEVENT\r\n");
    let identity = FileIdentity {
        size: 1,
        modified: None,
    };
    let stopped = || -> Box<dyn super::budget::Stopwatch> { Box::new(StoppedClock) };
    let mut files = [CalendarFile::default(), CalendarFile::default()];
    for (file, bytes) in files.iter_mut().zip([hostile, good]) {
        file.refresh(
            &mut || Fetched::Bytes(bytes.clone(), identity),
            &|_| {},
            &FakeZones { local: "UTC" },
            window(),
            &stopped,
        );
    }
    let good = files[1].agenda.as_ref().expect("the good file read");
    assert_eq!(files[1].state, FileState::Ready);
    assert_eq!(good.occurrences.len(), 1);
}
