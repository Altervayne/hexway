//! A file read the way a worker reads it: a writer met once and then not, a
//! writer met twice, a file cut short twice, a file that goes away, and real
//! throwaway files on disk for every refusal.

// -- Std Imports --
use std::cell::Cell;
use std::path::PathBuf;
use std::time::Duration;

// -- Crate Imports --
use super::agenda::Window;
use super::budget::Stopwatch;
use super::civil::CivilDate;
use super::source::{CalendarFile, FILE_CAP, Fetched, FileIdentity, FileState, RETRY_AFTER, fetch};
use super::test_support::{FakeZones, StoppedClock};

const GOOD: &[u8] = b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20261012T100000Z\r\nSUMMARY:a\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
const CUT: &[u8] = b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20261013T100000Z\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:2026";

const IDENTITY: FileIdentity = FileIdentity {
    size: 1,
    modified: None,
};

/// Refresh `file` with the answers of `answers`, in turn; the waits it made.
fn refresh(file: &mut CalendarFile, answers: Vec<Fetched>) -> Vec<Duration> {
    let mut answers = answers.into_iter();
    let waits = Cell::new(Vec::new());
    let stopped = || -> Box<dyn Stopwatch> { Box::new(StoppedClock) };
    let window = Window::around(CivilDate::new(2026, 10, 11).expect("a date")).expect("a window");
    file.refresh(
        &mut || answers.next().unwrap_or(Fetched::Missing),
        &|wait| {
            let mut made = waits.take();
            made.push(wait);
            waits.set(made);
        },
        &FakeZones { local: "UTC" },
        window,
        &stopped,
    );
    waits.take()
}

fn events(file: &CalendarFile) -> usize {
    file.agenda.as_ref().map_or(0, |agenda| agenda.occurrences.len())
}

#[test]
fn a_writer_met_once_is_waited_out_and_the_read_retried() {
    let mut file = CalendarFile::default();
    let waits = refresh(&mut file, vec![Fetched::Busy, Fetched::Bytes(GOOD.to_vec(), IDENTITY)]);
    assert_eq!(waits, [RETRY_AFTER]);
    assert_eq!(file.state, FileState::Ready);
    assert_eq!(events(&file), 1);
    assert_eq!(file.identity, Some(IDENTITY));
}

#[test]
fn a_writer_met_twice_keeps_the_last_good_events_marked_stale() {
    let mut file = CalendarFile::default();
    refresh(&mut file, vec![Fetched::Bytes(GOOD.to_vec(), IDENTITY)]);
    refresh(&mut file, vec![Fetched::Busy, Fetched::Busy]);
    assert_eq!(file.state, FileState::Stale);
    assert_eq!(events(&file), 1);
    refresh(&mut file, vec![Fetched::Bytes(CUT.to_vec(), IDENTITY), Fetched::Bytes(CUT.to_vec(), IDENTITY)]);
    assert_eq!(file.state, FileState::Stale);
    let kept = file.agenda.as_ref().expect("kept");
    assert_eq!(kept.occurrences[0].local_start.date.day, 12, "the last good read, not the cut one");
}

#[test]
fn a_file_cut_short_twice_with_nothing_kept_shows_what_read_marked_stale() {
    let mut file = CalendarFile::default();
    refresh(&mut file, vec![Fetched::Bytes(CUT.to_vec(), IDENTITY), Fetched::Bytes(CUT.to_vec(), IDENTITY)]);
    assert_eq!(file.state, FileState::Stale);
    assert_eq!(events(&file), 1);
}

#[test]
fn a_file_held_through_its_first_reads_is_in_use_not_stale() {
    let mut file = CalendarFile::default();
    refresh(&mut file, vec![Fetched::Busy, Fetched::Busy]);
    assert_eq!(file.state, FileState::InUse);
    assert!(file.agenda.is_none() && file.identity.is_none());
    refresh(&mut file, vec![Fetched::Bytes(GOOD.to_vec(), IDENTITY)]);
    assert_eq!(file.state, FileState::Ready);
}

#[test]
fn a_permanent_failure_drops_the_events() {
    for (failure, state) in [
        (Fetched::Missing, FileState::Missing),
        (Fetched::NoAccess, FileState::NoAccess),
        (Fetched::TooLarge, FileState::TooLarge),
        (Fetched::NotACalendar, FileState::NotACalendar),
    ] {
        let mut file = CalendarFile::default();
        refresh(&mut file, vec![Fetched::Bytes(GOOD.to_vec(), IDENTITY)]);
        refresh(&mut file, vec![failure]);
        assert_eq!(file.state, state);
        assert!(file.agenda.is_none());
    }
}

/// A throwaway folder for this test alone.
fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("hexway-calendar-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a scratch folder");
    folder
}

#[test]
fn real_files_are_fetched_or_refused_for_what_they_are() {
    let folder = scratch("fetch");
    let good = folder.join("good.ics");
    std::fs::write(&good, GOOD).expect("written");
    match fetch(&good) {
        Fetched::Bytes(bytes, identity) => {
            assert_eq!(bytes, GOOD);
            assert_eq!(identity.size, GOOD.len() as u64);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(fetch(&folder.join("absent.ics")), Fetched::Missing);
    assert_eq!(fetch(&folder), Fetched::Missing, "a folder is not a file");
    let card = folder.join("card.ics");
    std::fs::write(&card, b"BEGIN:VCARD\r\nEND:VCARD\r\n").expect("written");
    assert_eq!(fetch(&card), Fetched::NotACalendar);
    let large = folder.join("large.ics");
    let mut bytes = GOOD.to_vec();
    bytes.resize(FILE_CAP as usize + 1, b'\n');
    std::fs::write(&large, &bytes).expect("written");
    assert_eq!(fetch(&large), Fetched::TooLarge);
    std::fs::remove_dir_all(&folder).expect("cleaned up");
}

#[test]
fn a_new_zone_expands_the_kept_read_again_without_reading() {
    let mut file = CalendarFile::default();
    refresh(&mut file, vec![Fetched::Bytes(GOOD.to_vec(), IDENTITY)]);
    let hour = |file: &CalendarFile| file.agenda.as_ref().expect("an agenda").occurrences[0].local_start.hour();
    assert_eq!(hour(&file), 10);
    let window = Window::around(CivilDate::new(2026, 10, 11).expect("a date")).expect("a window");
    file.expand_again(&FakeZones { local: "Asia/Tokyo" }, window, &StoppedClock);
    assert_eq!(hour(&file), 19);
    assert_eq!(file.state, FileState::Ready);
}
