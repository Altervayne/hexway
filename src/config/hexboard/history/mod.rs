//! The sealed history: what was copied, in `%LOCALAPPDATA%\Hexboard\store`.
//! `key.hbk` is the key, wrapped for the Windows account (`key_file`);
//! `index.hbx` lists the items (`index_codec`); `items\<id>.hbi` holds each
//! item's header, thumbnail and content (`blob_codec`, `formats_codec`).
//! Everything is sealed in memory before a file is opened, so neither a file
//! nor a temporary one ever holds what was copied. Loading writes nothing.
//!
//! Two failures are told apart. A key that no longer unwraps reads as an empty
//! history, and the next write moves the whole folder aside and starts
//! another. A file that fails under a good key is that item's damage, or the
//! index's, which is then rebuilt from the items; its file is kept as `.bad`.
//! Neither deletes anything: an item's file is deleted only when the list says
//! its item was, or when the person clears everything (`store_clear`). A
//! rebuilt list has lost its pins, and says so until the person has been told
//! and `acknowledge` is called.

// Submodules.
mod blob_codec;
mod contents;
mod formats_codec;
mod index_codec;
mod key_file;
mod outcome;
mod own_files;
mod sealer;
mod store;
mod store_clear;
mod store_delete;
mod store_files;
mod store_read;
mod store_write;
mod stored_item;
mod tagged;
mod watcher_lock;
#[cfg(test)]
mod blob_tests;
#[cfg(test)]
mod clear_tests;
#[cfg(test)]
mod codec_tests;
#[cfg(test)]
mod crash_tests;
#[cfg(test)]
mod damage_tests;
#[cfg(test)]
mod rebuild_tests;
#[cfg(test)]
mod store_tests;
#[cfg(test)]
pub(crate) mod test_store;
#[cfg(test)]
mod unlisted_tests;

pub use contents::{ClockMarks, ClockMove, Contents, Entry, StoreCondition};
pub use formats_codec::{StoredFile, StoredFormat};
pub use outcome::{BlobError, ClearLeft, StoreError};
pub use sealer::{KeyKeeper, KeyRefused, MadeKey, SealError, Sealer};
pub use store::HistoryStore;
pub use store_delete::{delete_history, history_left};
pub use watcher_lock::WatcherLock;

/// Where a test makes a write stop dead, as a crash would.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CrashPoint {
    /// A file written and read back under its temporary name.
    BeforeRename(&'static str),
    /// A store with a lost key moved aside, the new one not started.
    AfterStoreSetAside,
    /// The blobs of the items going deleted, the index not written.
    AfterBlobsDeleted,
    /// A damaged index copied aside, the new one not written.
    AfterIndexSetAside,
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
