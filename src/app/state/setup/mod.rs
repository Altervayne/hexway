//! Setting Hexway up from its own surfaces: the Quickbar changed from Start's
//! edit mode, the apps, files and folders picked for a tile, a chip or an
//! editor's field, the routine and quick command editors' changes, their
//! test runs and hotkeys, and trust kept across the person's own edits.

// Submodules.
mod colour_actions;
mod creation;
mod editor_model;
mod first_run;
#[cfg(test)]
mod first_run_quit_tests;
mod handover;
mod handover_files;
mod handover_moves;
mod hive_editor;
mod hotkey_operation;
mod image_cleanup;
mod path_picks;
mod quickbar_edits;
mod record_commits;
mod record_runs;
mod setup_actions;
mod setup_export;
mod setup_import;
mod setup_io;
mod setup_words;
mod start_picture;
mod trust_carry;

pub(super) use first_run::{leave_first_run, open_setup_and_takeover};
pub(super) use handover::HandoverState;
pub(super) use hotkey_operation::hotkey_operation;
pub(super) use setup_import::SetupFilesState;
pub(in crate::app) use setup_io::SetupIoWorker;

pub(super) use path_picks::PathUse;
pub(super) use start_picture::START_BUTTON_IMPORT;
