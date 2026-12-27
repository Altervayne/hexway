//! The shelf's file: read once, written whole through a temporary file that
//! must read back, so the name always holds one whole record. A file with a
//! part that does not read is renamed beside itself first, and what did read
//! starts a new one: nothing the person put on the shelf is lost to a fault. A
//! file that cannot be read or set aside is left alone, and nothing is written
//! over it: it is read again when the shelf opens or changes. A change that
//! could not be saved waits for that too, and goes into the file with it.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::change::{ShelfChange, Taken};
use super::copies::LeftCopy;
use super::record::ShelfRecord;
use crate::config::decode::decode;
use crate::config::paths::hexway_folder;
use crate::config::settings::{SaveOutcome, SaveSnapshot, SettingsPaths, read_settings_bytes, save_without_save_points};
use crate::config::write_lock::{LockRefused, WriteLock};

const SHELF_FILE_NAME: &str = "shelf.ini";
const COPIES_FOLDER_NAME: &str = "shelf";
const HEADER: &str = "; Hexway's shelf: links to the files you put on it. Deleting this file empties the shelf and \
                      touches none of them.";
/// How many damaged copies are kept beside the file before no more is made.
const MOST_ASIDE: u32 = 20;

/// `%LOCALAPPDATA%\Hexway\shelf.ini`.
pub fn default_shelf_path() -> Option<PathBuf> {
    Some(hexway_folder("LOCALAPPDATA")?.join(SHELF_FILE_NAME))
}

/// `%LOCALAPPDATA%\Hexway\shelf`, where Hexway's own copies lie.
pub fn default_shelf_copies_folder() -> Option<PathBuf> {
    Some(hexway_folder("LOCALAPPDATA")?.join(COPIES_FOLDER_NAME))
}

/// The right to clear away the copies in a folder, given up when it drops:
/// one Hexway has it at a time.
#[derive(Debug)]
pub struct ShelfCopiesLock {
    _lock: WriteLock,
}

impl ShelfCopiesLock {
    /// Take the lock beside `folder`, or refuse at once when another process
    /// has it.
    pub fn take(folder: &Path) -> Result<ShelfCopiesLock, LockRefused> {
        WriteLock::take(folder).map(|lock| ShelfCopiesLock { _lock: lock })
    }
}

/// The shelf's record and the file it is kept in.
#[derive(Debug, Default)]
pub struct ShelfStore {
    /// What the file holds, as last read or written.
    record: ShelfRecord,
    /// The file as last read or written; `None` when there was none.
    baseline: Option<Vec<u8>>,
    /// Where it is kept; `None` leaves the record in memory alone.
    path: Option<PathBuf>,
    /// The file is there and could not be read yet.
    unread: bool,
    /// The changes still to be saved, the first one made first.
    waiting: Vec<ShelfChange>,
    /// Tells which file one is, for a copy that leaves the shelf; `None` where
    /// that cannot be told.
    marker: Option<fn(&Path) -> Option<String>>,
}

impl ShelfStore {
    /// The shelf kept at `path`, and what went wrong with its file, if
    /// anything did.
    pub fn open(path: Option<PathBuf>) -> (ShelfStore, Option<String>) {
        let mut store = ShelfStore { path, ..ShelfStore::default() };
        let fault = store.read_again().err();
        // What is there now is not this record's to replace.
        store.unread = fault.is_some();
        (store, fault)
    }

    /// The same shelf, a copy that leaves it marked by `marker`.
    pub fn marking(self, marker: fn(&Path) -> Option<String>) -> ShelfStore {
        ShelfStore { marker: Some(marker), ..self }
    }

    /// What is on the shelf: what the file holds, with every change that
    /// waits to be saved.
    pub fn record(&self) -> ShelfRecord {
        self.with_waiting().0
    }

    /// Make `change` and save it, with every change that still waits. It waits
    /// too when that fails.
    pub fn change(&mut self, change: ShelfChange) -> Result<Taken, String> {
        let before = self.record();
        self.waiting.push(change);
        if let Some(marker) = self.marker {
            let record = self.record();
            let leave = record.left_copies().filter(|left| left.mark.is_none() && !before.left_copies().any(|old| old == *left));
            let marks: Vec<_> = leave.filter_map(|left| Some((left.path.clone(), marker(&left.path)?))).collect();
            if !marks.is_empty() {
                self.waiting.push(ShelfChange::MarkLeft(marks));
            }
        }
        self.save_waiting()
    }

    /// Save the changes that wait. A file changed since is read again first,
    /// and the changes made to that. Returns what the last of them did.
    pub fn save_waiting(&mut self) -> Result<Taken, String> {
        if self.unread {
            self.read_again()?;
        }
        if self.waiting.is_empty() {
            return Ok(Taken::default());
        }
        for _ in 0..2 {
            let (record, taken) = self.with_waiting();
            if self.save(&record)? {
                self.record = record;
                self.waiting.clear();
                return Ok(taken);
            }
            self.read_again()?;
        }
        Err("shelf.ini kept changing while Hexway saved it".to_owned())
    }

    /// Whether a change is still to be saved.
    pub fn waits(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// Whether the file is there and could not be read yet.
    pub fn is_unread(&self) -> bool {
        self.unread
    }

    /// Those of `copies` that the file, read afresh, says left the shelf. None
    /// while a change waits to be saved, nor from a file that is gone or does
    /// not read whole: what it no longer says may be that one came back.
    pub fn copies_that_left(&self, copies: &[PathBuf]) -> Vec<LeftCopy> {
        let Some(path) = self.path.as_ref().filter(|_| !self.waits() && !self.unread) else {
            return Vec::new();
        };
        let text = read_settings_bytes(path).ok().flatten().and_then(|bytes| decode(&bytes).ok());
        let Some((record, true)) = text.map(|text| ShelfRecord::read(&text)) else {
            return Vec::new();
        };
        copies.iter().filter_map(|copy| record.has_let_go(copy).cloned()).collect()
    }

    /// Whether a copy, there or not, has the name `path` would give one.
    pub fn names_copy(&self, path: &Path) -> bool {
        self.record().names(path)
    }

    fn with_waiting(&self) -> (ShelfRecord, Taken) {
        let mut record = self.record.clone();
        let taken = self.waiting.iter().map(|change| change.apply(&mut record)).last();
        (record, taken.unwrap_or_default())
    }

    /// Read the file, and start a new one from what did read when part of it
    /// did not, the old one set aside.
    fn read_again(&mut self) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Ok(());
        };
        let bytes = read_settings_bytes(&path).map_err(|error| error.to_string())?;
        let Some(bytes) = bytes else {
            (self.record, self.baseline, self.unread) = (ShelfRecord::default(), None, false);
            return Ok(());
        };
        let (mut record, whole) = decode(&bytes).map_or((ShelfRecord::default(), false), |text| ShelfRecord::read(&text));
        if !whole {
            // Nothing goes on the word of a damaged file.
            record.forget_left();
            set_aside(&path)?;
            (self.record, self.baseline, self.unread) = (record, None, false);
            if let Err(error) = self.save(&self.record.clone()) {
                eprintln!("hexway: shelf.ini was not written again yet: {error}");
            }
            return Ok(());
        }
        (self.record, self.baseline, self.unread) = (record, Some(bytes), false);
        Ok(())
    }

    /// Write `record`. Returns false, nothing written, when the file is no
    /// longer the one last read.
    fn save(&mut self, record: &ShelfRecord) -> Result<bool, String> {
        let Some(path) = &self.path else {
            return Ok(true);
        };
        let lines = record.lines(HEADER);
        let bytes = lines.iter().flat_map(|line| [line.as_str(), "\r\n"]).collect::<String>().into_bytes();
        let snapshot = SaveSnapshot { revision: 0, bytes, lines, baseline: self.baseline.clone(), pins: Vec::new() };
        let paths = SettingsPaths { settings_file: path.clone(), backup_directory: None };
        match save_without_save_points(&paths, &snapshot) {
            SaveOutcome::Saved { bytes, .. } => {
                self.baseline = Some(bytes);
                Ok(true)
            }
            SaveOutcome::ChangedOnDisk { .. } => Ok(false),
            SaveOutcome::Refused(refused) => Err(format!("{refused:?}")),
            SaveOutcome::Failed(failed) => Err(format!("{failed:?}")),
        }
    }
}

/// Rename the file at `path` to the first free `shelf.damaged-<n>.ini` beside
/// it.
fn set_aside(path: &Path) -> Result<(), String> {
    let free = (1..=MOST_ASIDE)
        .map(|number| path.with_file_name(format!("shelf.damaged-{number}.ini")))
        .find(|aside| !aside.exists())
        .ok_or("every name for a damaged shelf.ini is taken")?;
    std::fs::rename(path, free).map_err(|error| error.to_string())
}
