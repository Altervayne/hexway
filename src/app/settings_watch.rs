//! The settings watch: when the Hexway folder changes, both files are read on
//! the watch thread, where a slow drive cannot stall a paint, and their bytes
//! wait in a slot for the UI thread, which parses them. Two changes before the
//! UI thread looks coalesce into the newest bytes. A watch that stops on its
//! own reports that too, so the UI thread can decide whether to watch again.

// -- Std Imports --
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

// -- Crate Imports --
use crate::config::read_settings_bytes;
use crate::platform::{FolderWatcher, SystemEvent, WatchedChanges, WorkerPoster};

/// What both files held after a change: `Ok(None)` for a file that is not
/// there. `ended` is set when the watch stopped on its own after reading them.
pub struct WatchedBytes {
    pub settings: io::Result<Option<Vec<u8>>>,
    pub config: io::Result<Option<Vec<u8>>>,
    pub ended: bool,
}

/// The newest bytes read and not yet taken by the UI thread.
pub type WatchSlot = Arc<Mutex<Option<WatchedBytes>>>;

/// Take the bytes waiting in the slot, if any.
pub fn take_watched_bytes(slot: &WatchSlot) -> Option<WatchedBytes> {
    slot.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// The files the watch reads, the folder it watches, and what it watches that
/// folder for: the files' own folder for file changes, or the folder above it
/// for the files' folder being created.
pub struct WatchedFiles {
    pub folder: PathBuf,
    pub changes: WatchedChanges,
    pub settings_file: PathBuf,
    pub config_file: PathBuf,
}

/// Reads both files on the watch thread and signals the host.
#[derive(Clone)]
struct WatchReporter {
    settings_file: PathBuf,
    config_file: PathBuf,
    slot: WatchSlot,
    poster: WorkerPoster,
}

impl WatchReporter {
    /// Read both files into the slot and signal the host. An end the host has
    /// not taken yet is kept when newer bytes replace the ones it came with.
    fn report(&self, ended: bool) {
        let read = WatchedBytes {
            settings: read_settings_bytes(&self.settings_file),
            config: read_config_bytes(&self.config_file),
            ended,
        };
        {
            let mut slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
            let ended = read.ended || slot.as_ref().is_some_and(|waiting| waiting.ended);
            *slot = Some(WatchedBytes { ended, ..read });
        }
        if let Err(error) = self.poster.post_signal(SystemEvent::WatchedFilesChanged) {
            eprintln!("hexway: settings change could not be posted: {error}");
        }
    }
}

/// Watch the folder of `files`, filling `slot` and signalling the host once the
/// watch is armed, after each settled change, and when the watch ends on its
/// own.
pub fn spawn_settings_watch(
    files: WatchedFiles,
    poster: WorkerPoster,
    slot: WatchSlot,
) -> io::Result<FolderWatcher> {
    let WatchedFiles {
        folder,
        changes,
        settings_file,
        config_file,
    } = files;
    let reporter = WatchReporter {
        settings_file,
        config_file,
        slot,
        poster,
    };
    let on_end = reporter.clone();
    FolderWatcher::spawn(
        &folder,
        changes,
        crate::platform::WatchPurpose::Settings,
        move || reporter.report(false),
        move || on_end.report(true),
    )
}

/// The bytes of `config.ini`, `None` when it is not there.
fn read_config_bytes(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
