//! The routines and quick commands: their lists on the Routines page, each
//! a door to the editor window, and the editor window's rows for the one
//! record it holds; and the hive editor. Each part of an editor is an
//! ordinary settings row built from the model, so the window's layout,
//! focus, fields and drawing serve it; every change goes back to the
//! application as one record edit, and nothing is written while a new step
//! or command is still incomplete.

// Submodules.
mod draft_edits;
mod draw;
mod draw_choices;
mod draw_steps;
mod draw_zones;
#[cfg(test)]
mod editor_app_tests;
mod editor_view;
#[cfg(test)]
mod editor_view_tests;
#[cfg(test)]
mod offered_actions_tests;
mod edits;
mod field;
pub(in crate::ui) mod hive_editor;
mod input;
mod input_parts;
mod model;
#[cfg(test)]
mod record_keys_tests;
#[cfg(test)]
mod record_life_tests;
mod record_open;
mod record_rows;
#[cfg(test)]
mod record_tests;
mod rows;
mod size;
mod step_head;
mod step_kind;
mod values;
mod words;
mod zones;

pub(in crate::ui) use draw_steps::StepAction;
#[cfg(test)]
pub(in crate::ui) use draw_zones::template_widths;
pub use hive_editor::{HiveAction, HiveLine, HiveZone, MemberLine};
pub use model::{
    ActionChoice, AppChoice, EditorItem, EditorModel, EditorRun, HiveChoice, RematchedStep, WindowChoice,
};
pub(in crate::ui) use model::DraftKind;
pub(in crate::ui) use zones::template_of;
pub use record_open::{RecordOpen, RecordRequest};
pub(in crate::ui) use record_rows::record_rows;
pub(in crate::ui) use rows::{EditorRow, is_editor_row, list_rows};
pub(in crate::ui) use size::editor_control_size;
pub(in crate::ui) use step_head::BADGE_ROOM;
pub(in crate::ui) use values::{editor_chosen, editor_text, editor_toggled, follow_typing};
pub(in crate::ui) use words::{record_name, row_reason, row_words};
