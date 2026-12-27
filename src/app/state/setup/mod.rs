//! Setting Hexway up from its own surfaces: the side panel changed from a
//! result's menu or Settings, the apps, files and folders picked for a tile,
//! an icon or an editor's field, the routine and quick command editors'
//! changes, their test runs and hotkeys, and trust kept across the person's
//! own edits.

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
mod record_commits;
mod record_runs;
mod setup_actions;
mod setup_export;
mod setup_glass;
mod setup_import;
mod setup_io;
mod setup_words;
mod settings_side;
mod side_builtins;
mod side_edits;
mod sign_in_switch;
mod start_side;
mod start_picture;
mod trust_carry;
mod updates_answer;

pub(super) use first_run::{leave_first_run, open_setup_and_takeover};
pub(super) use handover::HandoverState;
pub(super) use hotkey_operation::hotkey_operation;
pub(super) use setup_import::SetupFilesState;
pub(in crate::app) use setup_io::SetupIoWorker;
pub(in crate::app) use sign_in_switch::SignInWorker;

pub(super) use path_picks::PathUse;
pub(super) use side_builtins::{SIDE_BUILTINS, SIDE_PLACES, SIDE_TOOLS};
pub(super) use start_picture::START_BUTTON_IMPORT;
pub(super) use updates_answer::SetupAnswer;
