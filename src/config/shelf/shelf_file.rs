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
use super::record::ShelfRecord;
use crate::config::decode::decode;
use crate::config::paths::hexway_folder;
use crate::config::settings::{SaveOutcome, SaveSnapshot, SettingsPaths, read_settings_bytes, save_without_save_points};

const SHELF_FILE_NAME: &str = "shelf.ini";
const HEADER: &str = "; Hexway's shelf: links to the files you put on it. Deleting this file empties the shelf and \
                      touches none of them.";
/// How many damaged copies are kept beside the file before no more is made.
const MOST_ASIDE: u32 = 20;

/// `%LOCALAPPDATA%\Hexway\shelf.ini`.
pub fn default_shelf_path() -> Option<PathBuf> {
    Some(hexway_folder("LOCALAPPDATA")?.join(SHELF_FILE_NAME))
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

    /// What is on the shelf: what the file holds, with every change that
    /// waits to be saved.
    pub fn record(&self) -> ShelfRecord {
        self.with_waiting().0
    }

    /// Make `change` and save it, with every change that still waits. It waits
    /// too when that fails.
    pub fn change(&mut self, change: ShelfChange) -> Result<Taken, String> {
        self.waiting.push(change);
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
        let (record, whole) = decode(&bytes).map_or((ShelfRecord::default(), false), |text| ShelfRecord::read(&text));
        if !whole {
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
