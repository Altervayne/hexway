//! The modules' history stores: what Hexsnap made (screenshots, recordings,
//! text read from the screen) in `%LOCALAPPDATA%\Hexsnap\history\`, and what
//! Hexspan measured in `%LOCALAPPDATA%\Hexspan\history\`. Each store is one
//! `history.ini` in the house dialect, `[history] schema = 1` then one
//! `[entry.<id>]` per entry, with the clipboard-only images and any text
//! kept beside it in `payloads\<id>.png` and `payloads\<id>.txt`. The stores
//! never roam, are never exported and keep no save point. Changes land as
//! spool records (`spool\<id>-<written>-<writer>-<seq>.ini`) that a fold
//! applies under the writer lock; thumbnails are
//! `thumbnails\<id>-<rev>.png`. This module
//! holds the format (ids, entries, the read, the save under the writer
//! lock, the caps), the spool, the fold, removal and orphan adoption, and
//! the rule that tells what became of an entry's file.

// Submodules.
mod adoption;
mod apply;
mod caps;
mod entry;
mod entry_edits;
mod entry_fields;
mod entry_id;
mod file_state;
mod fold;
mod history_read;
mod purge;
mod removal;
mod spool;
mod spool_record;
mod store_read;
mod store_save;
mod thumbnails;
#[cfg(test)]
mod fold_crash_tests;
#[cfg(test)]
mod fold_held_tests;
#[cfg(test)]
mod fold_rule_tests;
#[cfg(test)]
mod fold_tests;
#[cfg(test)]
mod store_edge_tests;
#[cfg(test)]
mod store_tests;

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
pub use caps::{PAYLOAD_BYTES_CAP, PAYLOAD_COUNT_CAP};
pub use entry::{
    EntryBody, FileId, FileReference, HistoryEntry, Measure, Payload, Recording, Screenshot, Sound, TEXT_KEPT_MOST_BYTES, TextRead,
};
pub use entry_edits::{EditedFacts, RecordingFacts};
pub use entry_fields::EntryUpdate;
pub(in crate::config) use entry_fields::writable_instant;
pub use entry_id::EntryId;
pub use file_state::{FileSighting, FileState, SeenFile, file_state, is_other_volume, wants_id_lookup};
pub use fold::fold;
pub use history_read::read_history;
pub use purge::{PURGE_PAUSE, Purge, PurgeScope, purge};
pub(in crate::config) use spool::write_through;
pub use spool::{FOLD_AT, spool_count, spool_folder, write_payload, write_record};
pub use spool_record::{SpoolRecord, next_order};
pub use store_save::StoreNotSaved;
pub use thumbnails::{BurnEvent, MASTER_BOX, burn_masters, fit_within, master_path, master_size, write_master};
use crate::config::paths::product_folder;
use crate::config::{HEXSNAP_FILE, HEXSPAN_FILE};

const HISTORY_FOLDER_NAME: &str = "history";
const STORE_FILE_NAME: &str = "history.ini";
const PAYLOAD_FOLDER_NAME: &str = "payloads";

/// The module a store belongs to; each writes only its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryModule {
    Hexsnap,
    Hexspan,
}

/// What a payload holds: a clipboard-only image or kept text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadKind {
    Image,
    Text,
}

impl HistoryModule {
    /// The most entries its store keeps.
    pub fn count_cap(self) -> usize {
        match self {
            HistoryModule::Hexsnap => 500,
            HistoryModule::Hexspan => 200,
        }
    }

    /// Its store's folder, `%LOCALAPPDATA%\<Module>\history`; `None` when
    /// `%LOCALAPPDATA%` is unset.
    pub fn folder(self) -> Option<PathBuf> {
        let product = match self {
            HistoryModule::Hexsnap => HEXSNAP_FILE.folder,
            HistoryModule::Hexspan => HEXSPAN_FILE.folder,
        };
        Some(product_folder("LOCALAPPDATA", product)?.join(HISTORY_FOLDER_NAME))
    }

    /// Its name, as a diagnostic says it.
    pub fn name(self) -> &'static str {
        match self {
            HistoryModule::Hexsnap => "Hexsnap",
            HistoryModule::Hexspan => "Hexspan",
        }
    }

    /// The comment a new store starts with.
    pub(super) fn header(self) -> &'static str {
        match self {
            HistoryModule::Hexsnap => {
                "; Hexsnap keeps here the screenshots, recordings and text it made. Deleting it clears the history; \
                 your files stay."
            }
            HistoryModule::Hexspan => "; Hexspan keeps here the measures you copied. Deleting it clears the history.",
        }
    }
}

/// The store file in `folder`.
pub fn store_path(folder: &Path) -> PathBuf {
    folder.join(STORE_FILE_NAME)
}

/// Where the payload of entry `id` in `folder` lives.
pub fn payload_path(folder: &Path, id: &EntryId, kind: PayloadKind) -> PathBuf {
    let extension = match kind {
        PayloadKind::Image => "png",
        PayloadKind::Text => "txt",
    };
    payload_folder(folder).join(format!("{id}.{extension}"))
}

/// The payload folder of the store in `folder`.
fn payload_folder(folder: &Path) -> PathBuf {
    folder.join(PAYLOAD_FOLDER_NAME)
}

/// Where a test makes a write, a fold or a removal stop dead, as a crash
/// would.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CrashPoint {
    /// A record or payload written and read back, before its rename.
    BeforeRecordRename,
    /// The fold's save done, its records not yet deleted.
    AfterFoldSaved,
    /// The fold's records deleted, released files and the count cap not
    /// yet handled.
    AfterSpoolDeleted,
    /// The tombstones of the entries going written.
    AfterTombstones,
    /// Their payloads deleted, the sections not yet.
    AfterFilesDeleted,
}

#[cfg(test)]
thread_local! {
    static SIMULATED_CRASH: std::cell::Cell<Option<CrashPoint>> = const { std::cell::Cell::new(None) };
}

/// Stop dead at `point` when a test asked for it.
#[cfg(test)]
fn crash_at(point: CrashPoint) {
    if SIMULATED_CRASH.get() == Some(point) {
        panic!("simulated crash at {point:?}");
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::entry_id::EntryId;
    use super::{HistoryModule, PayloadKind, payload_path, store_path};
    use std::path::{Path, PathBuf};

    #[test]
    fn each_module_s_store_sits_in_its_own_local_folder() {
        // Read only: the paths are resolved, never created or written.
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("set"));
        assert_eq!(HistoryModule::Hexsnap.folder(), Some(local.join("Hexsnap").join("history")));
        assert_eq!(HistoryModule::Hexspan.folder(), Some(local.join("Hexspan").join("history")));
        let folder = Path::new(r"C:\scratch\history");
        assert_eq!(store_path(folder), Path::new(r"C:\scratch\history\history.ini"));
        let id = EntryId::from_parts(1_794_235_924, 0x1A2C, 1).unwrap();
        assert_eq!(
            payload_path(folder, &id, PayloadKind::Image),
            Path::new(r"C:\scratch\history\payloads\20261109-145204-00001a2c-0001.png")
        );
        assert_eq!(payload_path(folder, &id, PayloadKind::Text).extension().unwrap(), "txt");
        assert_eq!((HistoryModule::Hexsnap.count_cap(), HistoryModule::Hexspan.count_cap()), (500, 200));
    }
}
