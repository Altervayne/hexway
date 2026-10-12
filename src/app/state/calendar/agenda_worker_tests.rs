//! The agenda worker against stand-in files and zones: a file whose identity
//! did not move is not read again, while a new zone or a new day expands
//! what is held; a refused slot is said once; two slots the disk resolves to
//! one file read once; a file held by another program through its first
//! reads is in use; and a browsed range is expanded apart.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

// -- Crate Imports --
use super::agenda_worker::{AgendaRequest, FileSource, Refusal, Said, Slot, serve};
use crate::calendar::{
    CivilDate, Fetched, FileIdentity, FileState, FixedOffset, Window, ZoneProvider, ZoneRules,
};
use crate::config::{CALENDAR_FILE_SLOTS, CalendarPath};

const ICS: &[u8] = b"BEGIN:VCALENDAR\r\n\
BEGIN:VEVENT\r\nDTSTART:20261005T093000Z\r\nDTEND:20261005T094500Z\r\nSUMMARY:Standup\r\nRRULE:FREQ=YEARLY\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

/// Zones whose local one stands this many seconds off UTC, no other known.
struct Offset(i32);

impl ZoneProvider for Offset {
    fn resolve(&self, _id: &str) -> Option<Box<dyn ZoneRules>> {
        None
    }

    fn local(&self) -> Box<dyn ZoneRules> {
        Box::new(FixedOffset(self.0))
    }
}

/// Files in memory, counting the reads.
#[derive(Default)]
struct Files {
    held: RefCell<HashMap<PathBuf, (FileIdentity, Vec<u8>)>>,
    busy: Vec<PathBuf>,
    /// Paths the disk resolves to another.
    aliases: HashMap<PathBuf, PathBuf>,
    fetches: Cell<usize>,
}

impl Files {
    fn with(path: &str, size: u64) -> Files {
        let files = Files::default();
        files.put(path, size);
        files
    }

    fn put(&self, path: &str, size: u64) {
        let identity = FileIdentity { size, modified: None };
        self.held.borrow_mut().insert(PathBuf::from(path), (identity, ICS.to_vec()));
    }
}

impl FileSource for Files {
    fn identity(&self, path: &Path) -> Option<FileIdentity> {
        self.held.borrow().get(path).map(|(identity, _)| *identity)
    }

    fn fetch(&self, path: &Path) -> Fetched {
        self.fetches.set(self.fetches.get() + 1);
        if self.busy.iter().any(|busy| busy == path) {
            return Fetched::Busy;
        }
        match self.held.borrow().get(path) {
            Some((identity, bytes)) => Fetched::Bytes(bytes.clone(), *identity),
            None => Fetched::Missing,
        }
    }

    fn wait(&self, _pause: Duration) {}

    fn resolved(&self, path: &Path) -> Option<PathBuf> {
        let path = self.aliases.get(path).map_or(path, PathBuf::as_path);
        Some(path.to_path_buf())
    }
}

fn day(year: i32, month: u8, day: u8) -> CivilDate {
    CivilDate::new(year, month, day).expect("a date")
}

fn read(path: &str) -> CalendarPath {
    CalendarPath::Read(PathBuf::from(path))
}

fn request(paths: [CalendarPath; CALENDAR_FILE_SLOTS], zone_epoch: u64) -> AgendaRequest {
    AgendaRequest {
        generation: 1,
        paths,
        today: day(2026, 10, 5),
        zone_epoch,
        browse: None,
        own_folders: Vec::new(),
    }
}

fn only(path: CalendarPath) -> [CalendarPath; CALENDAR_FILE_SLOTS] {
    [path, CalendarPath::Unset, CalendarPath::Unset, CalendarPath::Unset]
}

/// The hour the standup starts on 5 October in what came back.
fn standup_hour(merged: &crate::calendar::MergedAgenda) -> Option<u32> {
    merged.on_day(day(2026, 10, 5)).first().map(|item| item.occurrence.local_start.hour())
}

#[test]
fn an_unchanged_file_is_not_read_again_and_a_new_zone_expands_what_is_held() {
    let files = Files::with(r"C:\cal.ics", 10);
    let mut slots: [Slot; CALENDAR_FILE_SLOTS] = Default::default();
    let quiet = &mut |_: usize, _: Said| {};
    let first = serve(&mut slots, request(only(read(r"C:\cal.ics")), 0), &files, &Offset(0), quiet);
    assert_eq!(standup_hour(&first.merged), Some(9));
    assert_eq!(first.slots[0].state, Some(FileState::Ready));
    let same = serve(&mut slots, request(only(read(r"C:\cal.ics")), 0), &files, &Offset(3600), quiet);
    assert_eq!(files.fetches.get(), 1, "an unchanged identity is not read");
    assert_eq!(standup_hour(&same.merged), Some(9), "nothing moved, nothing expanded");
    let moved = serve(&mut slots, request(only(read(r"C:\cal.ics")), 1), &files, &Offset(3600), quiet);
    assert_eq!(files.fetches.get(), 1);
    assert_eq!(standup_hour(&moved.merged), Some(10), "a new zone expands again");
    files.put(r"C:\cal.ics", 11);
    serve(&mut slots, request(only(read(r"C:\cal.ics")), 1), &files, &Offset(3600), quiet);
    assert_eq!(files.fetches.get(), 2, "a new identity is read");
}

#[test]
fn a_refused_slot_is_said_once_until_it_changes() {
    let files = Files::with(r"C:\cal.ics", 10);
    let mut slots: [Slot; CALENDAR_FILE_SLOTS] = Default::default();
    let said = RefCell::new(Vec::new());
    let mut say = |slot: usize, what: Said| said.borrow_mut().push((slot, what));
    let paths = [read(r"C:\cal.ics"), CalendarPath::SameAs(0), CalendarPath::HexwayFolder, CalendarPath::NotLocal];
    for _ in 0..3 {
        let outcome = serve(&mut slots, request(paths.clone(), 0), &files, &Offset(0), &mut say);
        assert_eq!(outcome.slots[1].refused, Some(Refusal::SameAs(0)));
    }
    let expected = [
        (2, Said::Refused(Refusal::SameAs(0))),
        (3, Said::Refused(Refusal::OwnFolder)),
        (4, Said::Refused(Refusal::NotLocal)),
    ];
    assert_eq!(said.borrow().as_slice(), expected);
}

#[test]
fn two_slots_the_disk_resolves_to_one_file_read_it_once() {
    let mut files = Files::with(r"C:\Calendars\work.ics", 10);
    files.aliases.insert(PathBuf::from(r"C:\CALEND~1\work.ics"), PathBuf::from(r"C:\Calendars\work.ics"));
    files.aliases.insert(PathBuf::from(r"C:\Short\x.ics"), PathBuf::from(r"C:\Hexway\x.ics"));
    let mut slots: [Slot; CALENDAR_FILE_SLOTS] = Default::default();
    let paths = [
        read(r"C:\Calendars\work.ics"),
        read(r"C:\CALEND~1\work.ics"),
        read(r"C:\Short\x.ics"),
        CalendarPath::Unset,
    ];
    let mut asked = request(paths, 0);
    asked.own_folders = vec![PathBuf::from(r"C:\Hexway")];
    let outcome = serve(&mut slots, asked, &files, &Offset(0), &mut |_, _| {});
    assert_eq!(outcome.slots[1].refused, Some(Refusal::SameAs(0)));
    assert_eq!(outcome.slots[2].refused, Some(Refusal::OwnFolder));
    assert_eq!(files.fetches.get(), 1);
    assert_eq!(outcome.merged.on_day(day(2026, 10, 5)).len(), 1, "one file, its events once");
}

#[test]
fn a_file_held_through_its_first_reads_is_in_use_and_said_so() {
    let mut files = Files::with(r"C:\cal.ics", 10);
    files.busy.push(PathBuf::from(r"C:\cal.ics"));
    let mut slots: [Slot; CALENDAR_FILE_SLOTS] = Default::default();
    let said = RefCell::new(Vec::new());
    let mut say = |slot: usize, what: Said| said.borrow_mut().push((slot, what));
    let outcome = serve(&mut slots, request(only(read(r"C:\cal.ics")), 0), &files, &Offset(0), &mut say);
    assert_eq!(outcome.slots[0].state, Some(FileState::InUse));
    assert_eq!(said.borrow().as_slice(), [(1, Said::State(FileState::InUse))]);
}

#[test]
fn a_browsed_range_is_expanded_apart_from_the_usual_window() {
    let files = Files::with(r"C:\cal.ics", 10);
    let mut slots: [Slot; CALENDAR_FILE_SLOTS] = Default::default();
    let range = Window {
        first: day(2028, 9, 1),
        last: day(2028, 11, 30),
    };
    let mut asked = request(only(read(r"C:\cal.ics")), 0);
    asked.browse = Some(range);
    let outcome = serve(&mut slots, asked, &files, &Offset(0), &mut |_, _| {});
    let later = day(2028, 10, 5);
    assert!(outcome.merged.on_day(later).is_empty(), "past the usual window");
    let (browsed_range, browsed) = outcome.browse.expect("the browsed range");
    assert_eq!(browsed_range, range);
    assert_eq!(browsed.on_day(later).len(), 1);
    assert_eq!(outcome.window, Window::around(day(2026, 10, 5)));
}
