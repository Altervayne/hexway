//! The Commands and routines page: the list of routines and quick commands,
//! "New routine" and "New quick command", and the editors for the record
//! that is open; and the hive editor on the Hives page. Each part of an editor is an ordinary settings row built
//! from the model, so the window's layout, focus, fields and drawing serve
//! it; every change goes back to the application as one record edit, and
//! nothing is written while a new step or command is still incomplete.

// Submodules.
mod draft_edits;
mod draw;
mod draw_choices;
mod draw_steps;
mod draw_zones;
#[cfg(test)]
mod editor_app_tests;
#[cfg(test)]
mod editor_view_tests;
mod edits;
mod field;
pub(in crate::ui) mod hive_editor;
mod input;
mod input_parts;
mod model;
mod rows;
mod size;
mod step_kind;
mod values;
mod words;
mod zones;

pub(in crate::ui) use draw_steps::StepAction;
#[cfg(test)]
pub(in crate::ui) use draw_zones::template_widths;
pub use hive_editor::{HiveAction, HiveLine, HiveZone, MemberLine};
pub use model::{ActionChoice, AppChoice, EditorItem, EditorModel, HiveChoice, WindowChoice};
#[cfg(test)]
pub(in crate::ui) use model::DraftKind;
pub(in crate::ui) use rows::{EditorRow, editor_rows, is_editor_row};
pub(in crate::ui) use size::editor_control_size;
pub(in crate::ui) use values::{editor_chosen, editor_text, editor_toggled, follow_typing};
pub(in crate::ui) use words::row_words;
