//! `settings.ini`: the file Hexway writes. Its store keeps the file as lines so
//! a save changes only what an edit touched; its session is the one path for
//! in-app changes and for changes found on disk; its save sequence writes
//! through a temporary file that must read back before it replaces anything.

// Submodules.
mod backup;
mod edit;
mod save;
mod save_message;
mod section_class;
mod session;
#[cfg(test)]
mod settings_regression;
mod store;

pub use edit::Edit;
pub use save::{
    SaveFailed, SaveOutcome, SaveSnapshot, SettingsPaths, read_settings_bytes, save_snapshot,
};
pub use session::{Committed, DiskChange, SettingsSession};
pub use store::{SettingsStore, StoreSource};
