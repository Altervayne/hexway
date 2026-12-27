//! `settings.ini`: the file Hexway writes. Its store keeps the file as lines so
//! a save changes only what an edit touched; every change is one of four store
//! operations, each recording what it replaced so a step can be undone; its
//! session is the one path for in-app changes and for changes found on disk;
//! its save sequence writes through a temporary file that must read back before
//! it replaces anything, keeping save points, some of them pinned.

// Submodules.
mod backup;
mod edit;
mod edit_key;
mod effect;
mod history;
mod history_plan;
mod line_editor;
mod operation;
#[cfg(test)]
mod operation_tests;
mod pinned_backup;
mod record_operation;
mod reset;
mod restore_schema;
mod save;
mod save_message;
mod save_without_backup;
mod section_class;
mod session;
mod session_change;
#[cfg(test)]
mod shared_history_tests;
#[cfg(test)]
mod settings_regression;
mod store;
mod step_label;
mod store_view;
mod typed_edit;

pub use edit::EditRefused;
pub use effect::{SettingsEffect, effect_of};
pub use typed_edit::Edit;
pub use reset::{reset_operation, reset_operations};
pub(in crate::config) use reset::older_name_removal;
pub use history::{Amended, History, Step, StepDirection};
pub use step_label::StepLabel;
pub use history_plan::plan_step;
pub(in crate::config) use history_plan::plan_step_on;
pub(in crate::config) use line_editor::LineEditor;
pub use operation::{Change, StoreOperation};
pub use restore_schema::restore_for_schema;
pub use pinned_backup::{BackupPin, VersionChange, keep_copy, pin_before_version_change};
pub use save::{
    SaveFailed, SaveOutcome, SaveRefused, SaveSnapshot, SettingsPaths, read_settings_bytes,
    save_snapshot,
};
pub(in crate::config) use save_without_backup::save_without_save_points;
pub use session::{Applied, Committed, DiskChange, KeptContent, SettingsSession};
#[cfg(test)]
pub use store::store_from_text;
pub use store::{SettingsStore, StoreSource};
