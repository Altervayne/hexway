//! What the settings session hands back: the outcome of a commit, and what
//! bytes found on disk meant.

// -- Crate Imports --
use super::edit::EditRefused;
use super::operation::{Change, StoreOperation};
use super::pinned_backup::BackupPin;
use super::save::{SaveRefused, SaveSnapshot};

/// What a commit produced: the snapshot to hand to the writer, the reason
/// saving is refused the first time that reason comes up, and what changed.
#[derive(Debug, Default)]
pub struct Committed {
    pub snapshot: Option<SaveSnapshot>,
    pub refused: Option<SaveRefused>,
    pub changes: Vec<Change>,
}

/// What bytes found on disk meant.
#[derive(Debug)]
pub enum DiskChange {
    /// The bytes are the ones Hexway last loaded or wrote: nothing changed.
    Unchanged,
    /// The bytes are a snapshot Hexway handed to the writer: its own save.
    OwnWrite,
    /// The bytes do not decode. The last store read stays in use, and nothing
    /// is saved over the file until it reads again.
    Unreadable { reason: String },
    /// The file changed outside Hexway and was reloaded. Operations not yet
    /// saved were replayed; any that no longer apply were dropped. A file
    /// deleted or emptied under Hexway hands back the last bytes Hexway
    /// loaded or wrote of it, to keep as a copy, and says so: the history of
    /// changes made to what it held no longer applies.
    Reloaded {
        committed: Committed,
        dropped_edits: Vec<(StoreOperation, EditRefused)>,
        kept_content: Option<KeptContent>,
        emptied: bool,
    },
}

/// What a deleted or emptied file held, and why it is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptContent {
    pub bytes: Vec<u8>,
    pub pin: BackupPin,
}

impl KeptContent {
    /// What a file Hexway last saw holding `held` keeps now that it was
    /// deleted (`deleted`) or emptied: nothing when it held nothing.
    pub(super) fn of(held: Option<Vec<u8>>, deleted: bool) -> Option<KeptContent> {
        let pin = if deleted {
            BackupPin::Removed
        } else {
            BackupPin::BeforeEmpty
        };
        held.filter(|bytes| !bytes.is_empty())
            .map(|bytes| KeptContent { bytes, pin })
    }
}
