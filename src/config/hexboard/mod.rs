//! Hexboard's own files, the clipboard history's: its `settings.ini` (whether
//! and how much is kept, what it opens from, and the apps never kept) and its
//! `state.ini` (the pause and the panel's filter). The settings file is a side
//! file (`hexpick::side_file`): read, edited and saved by the same store under
//! Hexboard's header, in Hexboard's folders. This module holds its key table,
//! its tokens, the exclusion records, the state file, where the files sit, and
//! the sealed history itself (`history`).
//! Loading and naming a path create nothing.

// Submodules.
mod consent;
mod exclusions;
mod history;
mod keys;
mod paths;
mod state;
mod tokens;

pub use consent::{HeldConsent, forget_consent, give_consent_back, hold_consent, is_answer};
pub use exclusions::{Exclusion, ExclusionRefused, exclusion_operations, exclusion_record, exclusion_removal};
pub(in crate::config) use exclusions::{is_exclusion_record, read_exclusions};
#[cfg(test)]
pub(crate) use history::test_store;
pub use history::{
    BlobError, ClearLeft, ClockMarks, ClockMove, Contents, Entry, HistoryStore, KeyKeeper, KeyRefused, MadeKey, SealError, Sealer, StoreCondition,
    StoreError, StoredFile, StoredFormat, WatcherLock,
    delete_history, history_left,
};
pub use keys::{HexboardKey, HexboardSettings};
pub(in crate::config) use keys::is_hexboard_key;
pub(in crate::config) use keys::{read_settings as read_board_settings, read_win_v};
pub use paths::{hexboard_state_path, hexboard_store_path};
pub use state::{HexboardState, HexboardStateChange, load_hexboard_state, save_hexboard_state};
pub use tokens::{HidePreviews, HistoryOpens, PanelFilter, Pause};
