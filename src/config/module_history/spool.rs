//! The spool: one small file per change,
//! `spool\<id>-<written>-<writer>-<seq>.ini` (see `RecordOrder`), holding
//! one record (`spool_record`). A record is written to `<name>.tmp`,
//! created new, synced and read back, then moved to its `.ini` name by the
//! platform's never-replace rename (handed in by the caller, so `config`
//! names no platform call), so a crash leaves either a whole record or a
//! temporary file no reader takes, and no record ever replaces another. Adds
//! never wait on the writer lock: the fold folds them into `history.ini`
//! later.
//!
//! A payload, `payloads\<id>.png` or `.txt`, is written before the add that
//! names it, and only then: an update never attaches one, and a payload whose
//! entry does not keep it is deleted at the next fold.
//!
//! A record file that does not read at all (empty, undecodable, no section,
//! both sections) is renamed `<name>.bad` by the fold, kept and never read
//! again; one holding only sections of a newer format is left where it is
//! for the build that wrote it.

// -- Std Imports --
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

// -- Crate Imports --
use super::entry_id::{EntryId, RecordName};
use super::spool_record::SpoolRecord;
use super::{PayloadKind, payload_path};
use crate::config::{KeepingRename, write_once};

/// The number of spool records at which the writer folds.
pub const FOLD_AT: usize = 32;
/// A day in seconds: how old a temporary file, an orphan payload or a
/// waiting update must be before it is swept, adopted or dropped.
pub const DAY: i64 = 86_400;
/// How long a payload or thumbnail no entry names yet is left alone: a
/// writer may be about to write the record that names it.
pub const IN_FLIGHT_GRACE: i64 = 120;

const SPOOL_FOLDER_NAME: &str = "spool";
const RECORD_EXTENSION: &str = "ini";
pub(super) const TEMPORARY_SUFFIX: &str = ".tmp";
pub(super) const SET_ASIDE_SUFFIX: &str = ".bad";
// The most names a record tries before its write is refused.
const NAME_TRIES: usize = 1000;

/// What the spool held: the records that read, in fold order, and the
/// files that did not read at all.
pub(super) struct SpoolScan {
    pub(super) records: Vec<(SpoolRecord, PathBuf)>,
    pub(super) unread: Vec<PathBuf>,
    /// A record could not be read (held open): it may name a payload.
    pub(super) busy: bool,
    /// A record is of a newer format: it may name a payload.
    pub(super) foreign: bool,
}

impl SpoolScan {
    /// Whether a record this scan could not judge may name a payload, so
    /// nothing unnamed may be deleted.
    pub(super) fn is_unsure(&self) -> bool {
        self.busy || self.foreign
    }
}

/// The spool folder of the store in `folder`.
pub fn spool_folder(folder: &Path) -> PathBuf {
    folder.join(SPOOL_FOLDER_NAME)
}

/// The file of the record `name` in the spool of the store in `folder`.
pub(super) fn record_path(folder: &Path, name: &RecordName) -> PathBuf {
    spool_folder(folder).join(format!("{name}.{RECORD_EXTENSION}"))
}

/// The ids every record file in the spool of the store in `folder` names,
/// read or not.
pub(super) fn spool_ids(folder: &Path) -> Vec<EntryId> {
    record_files(&spool_folder(folder)).into_iter().map(|(name, _)| name.id).collect()
}

/// Write `record` into the spool of the store in `folder`; returns its path.
/// `rename` is the platform's never-replace move, so a record is never
/// moved over another: when its name is taken, the next sequence of its
/// writer is tried.
pub fn write_record(folder: &Path, record: &SpoolRecord, rename: KeepingRename) -> io::Result<PathBuf> {
    let spool = spool_folder(folder);
    std::fs::create_dir_all(&spool)?;
    let bytes = record.text();
    let mut name = record.name.clone();
    for _ in 0..NAME_TRIES {
        let path = record_path(folder, &name);
        let temporary = with_suffix(&path, TEMPORARY_SUFFIX);
        write_temporary(&temporary, bytes.as_bytes())?;
        #[cfg(test)]
        super::crash_at(super::CrashPoint::BeforeRecordRename);
        match rename(&temporary, &path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                let _ = std::fs::remove_file(&temporary);
                name.order = name.order.next();
            }
            Err(error) => {
                let _ = std::fs::remove_file(&temporary);
                return Err(error);
            }
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "every record name tried is taken"))
}

/// Write the payload of entry `id` beside the store in `folder`, replacing
/// one already there; returns its path.
pub fn write_payload(folder: &Path, id: &EntryId, kind: PayloadKind, bytes: &[u8]) -> io::Result<PathBuf> {
    let path = payload_path(folder, id, kind);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    write_through_temporary(&path, bytes)?;
    Ok(path)
}

/// Write `bytes` to `<path>.tmp`, then rename it over `path`; a write or
/// rename that fails takes the temporary file away.
pub(super) fn write_through_temporary(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_through(&with_suffix(path, TEMPORARY_SUFFIX), path, bytes, |from, to| std::fs::rename(from, to))
}

/// Write `bytes` to `temporary`, then move it to `path` with `rename`; a
/// write or a move that fails takes the temporary file away.
pub(in crate::config) fn write_through(
    temporary: &Path,
    path: &Path,
    bytes: &[u8],
    rename: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    let written = write_temporary(temporary, bytes).and_then(|()| rename(temporary, path));
    if written.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    written
}

/// Write `bytes` to `temporary`, created new, synced and read back; a file
/// a crash left there is replaced.
fn write_temporary(temporary: &Path, bytes: &[u8]) -> io::Result<()> {
    match std::fs::remove_file(temporary) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    write_once(temporary, bytes)
}

/// How many records wait in the spool of the store in `folder`.
pub fn spool_count(folder: &Path) -> usize {
    record_files(&spool_folder(folder)).len()
}

/// Read the spool of the store in `folder`: records in order (written,
/// writer, sequence), then by id. A file another process holds is left
/// for the next fold.
pub(super) fn scan_spool(folder: &Path) -> SpoolScan {
    let mut scan = SpoolScan { records: Vec::new(), unread: Vec::new(), busy: false, foreign: false };
    for (name, path) in record_files(&spool_folder(folder)) {
        let Ok(bytes) = std::fs::read(&path) else {
            scan.busy = true;
            continue;
        };
        match SpoolRecord::from_bytes(name, &bytes) {
            Ok(Some(record)) => scan.records.push((record, path)),
            Ok(None) => scan.foreign = true,
            Err(()) => scan.unread.push(path),
        }
    }
    scan.records.sort_by(|(left, _), (right, _)| {
        left.name.order.cmp(&right.name.order).then_with(|| left.name.id.cmp(&right.name.id))
    });
    scan
}

/// Rename a record file that does not read to `<name>.bad`, said once.
pub(super) fn set_aside_record(path: &Path) -> bool {
    let renamed = std::fs::rename(path, with_suffix(path, SET_ASIDE_SUFFIX)).is_ok();
    if renamed {
        eprintln!("hexway: a history record that did not read was set aside");
    }
    renamed
}

/// Delete each temporary file in `folders` older than a day at `now`.
pub(super) fn sweep_temporaries(folders: &[PathBuf], now: i64) {
    sweep_files(folders, TEMPORARY_SUFFIX, DAY, now);
}

/// Delete each file in `folders` whose name ends with `suffix` and that is
/// older than `seconds` at `now`; `i64::MIN` takes any age.
pub(super) fn sweep_files(folders: &[PathBuf], suffix: &str, seconds: i64, now: i64) {
    for folder in folders {
        let Ok(listed) = std::fs::read_dir(folder) else {
            continue;
        };
        for path in listed.filter_map(|item| Some(item.ok()?.path())) {
            let named = path.to_str().is_some_and(|text| text.ends_with(suffix));
            if named && (seconds == i64::MIN || is_older_than(&path, seconds, now)) {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}

/// Whether the file at `path` was last written more than `seconds` before
/// `now` (seconds since 1970 UTC).
pub(super) fn is_older_than(path: &Path, seconds: i64, now: i64) -> bool {
    let written = std::fs::metadata(path).and_then(|metadata| metadata.modified()).ok();
    let written = written.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    written.is_some_and(|written| now.saturating_sub(i64::try_from(written.as_secs()).unwrap_or(i64::MAX)) > seconds)
}

/// Every record file in `spool`, by name.
fn record_files(spool: &Path) -> Vec<(RecordName, PathBuf)> {
    let Ok(listed) = std::fs::read_dir(spool) else {
        return Vec::new();
    };
    listed
        .filter_map(|item| {
            let path = item.ok()?.path();
            let stem = path.file_name()?.to_str()?.strip_suffix(&format!(".{RECORD_EXTENSION}"))?;
            Some((RecordName::parse(stem)?, path))
        })
        .collect()
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}
