//! The agenda worker's slots: compared again once the disk resolves their
//! files' names (a short name, a link, another spelling), so two slots naming
//! one file read it once and a file in Hexway's own folders is refused; each
//! read when its file changed, else expanded again for a new day or zone;
//! the local day its file was last written; and why one is not ready, said
//! on stderr by its number, never by its path.

// -- Std Imports --
use std::path::PathBuf;
use std::time::{Instant, UNIX_EPOCH};

// -- Crate Imports --
use super::agenda_worker::{FileSource, Refusal, Said, Slot};
use crate::calendar::{
    CalendarFile, CivilDate, FileState, Stopwatch, WallTime, Window, ZoneProvider, wall_of_instant,
};
use crate::config::{CALENDAR_FILE_SLOTS, CalendarPath};

/// The slots with each file the disk resolves compared again: one that is
/// an earlier slot's file, or lies in Hexway's own folders, is refused.
pub(super) fn resolve_slots(
    paths: &[CalendarPath; CALENDAR_FILE_SLOTS],
    own_folders: &[PathBuf],
    source: &dyn FileSource,
) -> [CalendarPath; CALENDAR_FILE_SLOTS] {
    let resolved: Vec<Option<PathBuf>> = paths
        .iter()
        .map(|path| match path {
            CalendarPath::Read(path) => source.resolved(path),
            _ => None,
        })
        .collect();
    let own: Vec<PathBuf> = own_folders.iter().filter_map(|folder| source.resolved(folder)).collect();
    std::array::from_fn(|slot| {
        let Some(this) = &resolved[slot] else {
            return paths[slot].clone();
        };
        if let Some(earlier) = (0..slot).find(|earlier| resolved[*earlier].as_ref() == Some(this)) {
            return CalendarPath::SameAs(earlier);
        }
        if own.iter().any(|folder| this.starts_with(folder)) {
            return CalendarPath::HexwayFolder;
        }
        paths[slot].clone()
    })
}

/// Read `path` into `slot` when it changed since its last read, else expand
/// what the slot holds when the day or the zone moved.
pub(super) fn read_slot(
    slot: &mut Slot,
    path: PathBuf,
    window: Window,
    zone_epoch: u64,
    source: &dyn FileSource,
    zones: &dyn ZoneProvider,
) {
    if slot.path.as_ref() != Some(&path) {
        *slot = Slot {
            path: Some(path.clone()),
            said: slot.said.take(),
            ..Slot::default()
        };
    }
    let identity = source.identity(&path);
    let fresh = slot.file.state == FileState::Ready && identity.is_some() && identity == slot.file.identity;
    if !fresh {
        let stopwatch = || -> Box<dyn Stopwatch> { Box::new(Instant::now()) };
        slot.file.refresh(&mut || source.fetch(&path), &|pause| source.wait(pause), zones, window, &stopwatch);
    } else if slot.window != Some(window) || slot.zone_epoch != zone_epoch {
        slot.file.expand_again(zones, window, &Instant::now());
    }
    slot.window = Some(window);
    slot.zone_epoch = zone_epoch;
}

/// The local day `file` was last written.
pub(super) fn updated_day(file: &CalendarFile, zones: &dyn ZoneProvider) -> Option<CivilDate> {
    let modified = file.identity?.modified?;
    let seconds = modified.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    let local = zones.local();
    WallTime::from_wall_seconds(wall_of_instant(local.as_ref(), seconds)).map(|wall| wall.date)
}

/// Say on stderr, by its number and never by its path, why slot `number`
/// is not ready.
pub(super) fn say(number: usize, said: Said) {
    match said {
        Said::State(FileState::Stale) => {
            eprintln!("hexway: calendar file {number}: being written or too slow, so its last good events show");
        }
        Said::State(FileState::InUse) => {
            eprintln!("hexway: calendar file {number}: in use by another program, trying again");
        }
        Said::State(FileState::Missing) => eprintln!("hexway: calendar file {number}: not found"),
        Said::State(FileState::NoAccess) => eprintln!("hexway: calendar file {number}: no access"),
        Said::State(FileState::TooLarge) => {
            eprintln!("hexway: calendar file {number}: over 16 MB, so it is not read");
        }
        Said::State(FileState::NotACalendar) => {
            eprintln!("hexway: calendar file {number}: not a calendar");
        }
        Said::State(FileState::TooSlow) => eprintln!("hexway: calendar file {number}: too slow to read"),
        Said::State(FileState::Ready | FileState::Unread) => {}
        Said::Refused(Refusal::SameAs(earlier)) => eprintln!(
            "hexway: calendar file {number}: the same file as file {}, so it is not read",
            earlier + 1
        ),
        Said::Refused(Refusal::OwnFolder) => {
            eprintln!("hexway: calendar file {number}: in Hexway's own folder, so it is not read");
        }
        Said::Refused(Refusal::NotLocal) => {
            eprintln!("hexway: calendar file {number}: not a full path on this PC once expanded, so it is not read");
        }
    }
}
