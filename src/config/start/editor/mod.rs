//! The routine and quick command editors' side of the file: each record read
//! with its keys as written, and every change an editor makes built as store
//! operations against the file as it is now, refused whole when it would
//! leave a usable routine or command unable to run.

// Submodules.
mod arguments;
#[cfg(test)]
mod editor_place_tests;
#[cfg(test)]
mod editor_safety_tests;
#[cfg(test)]
mod editor_tests;
mod entries;
mod record_edit;
mod record_helpers;
mod removals;
mod step_edits;
mod usable_guard;

pub use arguments::{join_arguments, split_arguments};
pub use entries::{EditorRecords, RecordKeys, RoutineEntries, StepEntries, editor_records};
pub use record_edit::{RecordEdit, RecordRefusal, record_operations};
