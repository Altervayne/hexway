//! One calendar file, read on a worker: its size checked before a byte is
//! read, its identity (size and last write) taken before and after the read,
//! and a read that met a writer retried once after a second. A read that
//! still fails keeps the last good events, marked stale, so a half-written
//! export is never shown as the truth; a file that is gone, refused or not a
//! calendar drops them, so a moved file cannot show a cancelled meeting.
//! Hexway opens the file for reading only, with std's sharing, so Outlook or
//! a sync client can replace it mid-read; nothing is written, locked or kept
//! on disk.

// -- Std Imports --
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::time::{Duration, SystemTime};

// -- Crate Imports --
use super::agenda::{FileAgenda, Window, expand_calendar};
use super::budget::{Budget, READ_TIME, Stopwatch};
use super::ics::{ParsedCalendar, opens_as_calendar, read_calendar, without_mark};
use super::zone::ZoneProvider;

/// The largest file read.
pub const FILE_CAP: u64 = 16 * 1024 * 1024;

/// The wait before a read that met a writer is tried again.
pub const RETRY_AFTER: Duration = Duration::from_secs(1);

// Windows' answers when another process holds the file in a way that bars
// reading it: a sharing or a lock violation.
const SHARING_VIOLATION: i32 = 32;
const LOCK_VIOLATION: i32 = 33;

/// What tells one version of a file from the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileIdentity {
    pub size: u64,
    pub modified: Option<SystemTime>,
}

/// One attempt at a file's bytes. Its `Debug` prints a length, never the
/// bytes.
#[derive(PartialEq, Eq)]
pub enum Fetched {
    Bytes(Vec<u8>, FileIdentity),
    /// Another program is writing it, or holds it.
    Busy,
    Missing,
    NoAccess,
    TooLarge,
    NotACalendar,
}

impl std::fmt::Debug for Fetched {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fetched::Bytes(bytes, identity) => {
                write!(formatter, "Bytes({} bytes, {identity:?})", bytes.len())
            }
            Fetched::Busy => formatter.write_str("Busy"),
            Fetched::Missing => formatter.write_str("Missing"),
            Fetched::NoAccess => formatter.write_str("NoAccess"),
            Fetched::TooLarge => formatter.write_str("TooLarge"),
            Fetched::NotACalendar => formatter.write_str("NotACalendar"),
        }
    }
}

/// Where a file stands after its last read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileState {
    /// Nothing read yet.
    Unread,
    Ready,
    /// A re-read met a write or ran out of time: the last good events show.
    Stale,
    /// Another program held the file through every read so far, and nothing
    /// was ever read from it.
    InUse,
    Missing,
    NoAccess,
    TooLarge,
    NotACalendar,
    /// The first read ran out of time.
    TooSlow,
}

/// One file's state, its last good read and what it expands to.
#[derive(Debug)]
pub struct CalendarFile {
    pub state: FileState,
    pub identity: Option<FileIdentity>,
    pub agenda: Option<FileAgenda>,
    /// Kept so a new window or zone expands again without a fresh read.
    parsed: Option<ParsedCalendar>,
}

impl Default for CalendarFile {
    fn default() -> Self {
        CalendarFile {
            state: FileState::Unread,
            identity: None,
            agenda: None,
            parsed: None,
        }
    }
}

/// The identity of what `path` names, `None` for a folder.
fn identity_of(path: &Path) -> Result<Option<FileIdentity>, Fetched> {
    let metadata = std::fs::metadata(path).map_err(|error| refusal(&error))?;
    Ok(metadata.is_file().then(|| FileIdentity {
        size: metadata.len(),
        modified: metadata.modified().ok(),
    }))
}

/// The identity of the file `path` names now, `None` when there is none to
/// read: a worker compares it with the last read's before reading again.
pub fn identity_now(path: &Path) -> Option<FileIdentity> {
    identity_of(path).ok().flatten()
}

fn refusal(error: &std::io::Error) -> Fetched {
    match (error.kind(), error.raw_os_error()) {
        (_, Some(SHARING_VIOLATION | LOCK_VIOLATION)) => Fetched::Busy,
        (ErrorKind::NotFound, _) => Fetched::Missing,
        _ => Fetched::NoAccess,
    }
}

/// One attempt at `path`'s bytes, its identity the same before and after.
pub fn fetch(path: &Path) -> Fetched {
    let before = match identity_of(path) {
        Ok(Some(identity)) => identity,
        Ok(None) => return Fetched::Missing,
        Err(refused) => return refused,
    };
    if before.size > FILE_CAP {
        return Fetched::TooLarge;
    }
    let mut bytes = Vec::new();
    let read = File::open(path).and_then(|file| file.take(FILE_CAP + 1).read_to_end(&mut bytes));
    if let Err(error) = read {
        return refusal(&error);
    }
    if bytes.len() as u64 > FILE_CAP {
        return Fetched::TooLarge;
    }
    match identity_of(path) {
        Ok(Some(after)) if after == before => {}
        Ok(_) | Err(_) => return Fetched::Busy,
    }
    if !opens_as_calendar(&without_mark(&bytes)) {
        return Fetched::NotACalendar;
    }
    Fetched::Bytes(bytes, before)
}

impl CalendarFile {
    /// Read the file again through `fetch`, waiting through `wait` before
    /// the one retry, and expand it over `window`.
    pub fn refresh(
        &mut self,
        fetch: &mut dyn FnMut() -> Fetched,
        wait: &dyn Fn(Duration),
        zones: &dyn ZoneProvider,
        window: Window,
        stopwatch: &dyn Fn() -> Box<dyn Stopwatch>,
    ) {
        let mut partial = None;
        for attempt in 0..2 {
            if attempt > 0 {
                wait(RETRY_AFTER);
            }
            let (bytes, identity) = match fetch() {
                Fetched::Bytes(bytes, identity) => (bytes, identity),
                Fetched::Busy => continue,
                permanent => {
                    self.state = match permanent {
                        Fetched::Missing => FileState::Missing,
                        Fetched::TooLarge => FileState::TooLarge,
                        Fetched::NotACalendar => FileState::NotACalendar,
                        _ => FileState::NoAccess,
                    };
                    self.agenda = None;
                    self.parsed = None;
                    self.identity = None;
                    return;
                }
            };
            let clock = stopwatch();
            let mut budget = Budget::new(clock.as_ref(), READ_TIME);
            let parsed = read_calendar(&bytes, &mut budget);
            if parsed.out_of_time {
                self.ran_out_of_time();
                return;
            }
            if !parsed.complete {
                partial = Some((parsed, identity));
                continue;
            }
            let agenda = expand_calendar(&parsed, zones, window, &mut budget);
            if agenda.out_of_time {
                self.ran_out_of_time();
                return;
            }
            *self = CalendarFile {
                state: FileState::Ready,
                identity: Some(identity),
                agenda: Some(agenda),
                parsed: Some(parsed),
            };
            return;
        }
        self.state = FileState::Stale;
        // With nothing good to keep, what did read shows, marked stale.
        match (&self.agenda, partial) {
            (None, Some((parsed, identity))) => {
                let clock = stopwatch();
                let mut budget = Budget::new(clock.as_ref(), READ_TIME);
                let agenda = expand_calendar(&parsed, zones, window, &mut budget);
                self.identity = Some(identity);
                if agenda.out_of_time {
                    self.state = FileState::TooSlow;
                } else {
                    self.agenda = Some(agenda);
                }
                self.parsed = Some(parsed);
            }
            (None, None) => self.state = FileState::InUse,
            (Some(_), _) => {}
        }
    }

    /// The last good read expanded over `window`, kept apart from the
    /// agenda held: a month browsed beyond the usual window.
    pub fn expand_over(
        &self,
        zones: &dyn ZoneProvider,
        window: Window,
        stopwatch: &dyn Stopwatch,
    ) -> Option<FileAgenda> {
        let parsed = self.parsed.as_ref()?;
        let mut budget = Budget::new(stopwatch, READ_TIME);
        let agenda = expand_calendar(parsed, zones, window, &mut budget);
        (!agenda.out_of_time).then_some(agenda)
    }

    /// Expand the last good read over a new window or in a new zone.
    pub fn expand_again(
        &mut self,
        zones: &dyn ZoneProvider,
        window: Window,
        stopwatch: &dyn Stopwatch,
    ) {
        if let Some(parsed) = &self.parsed {
            let mut budget = Budget::new(stopwatch, READ_TIME);
            let agenda = expand_calendar(parsed, zones, window, &mut budget);
            if agenda.out_of_time {
                self.ran_out_of_time();
            } else {
                self.agenda = Some(agenda);
            }
        }
    }

    fn ran_out_of_time(&mut self) {
        self.state = if self.agenda.is_some() {
            FileState::Stale
        } else {
            FileState::TooSlow
        };
    }
}
