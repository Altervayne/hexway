//! The Routines page's rows, built from the model: the routines, then the
//! quick commands, each a door row opening the editor window, each list
//! ending with the row that makes a new one; and what a command's and a
//! step's fields are, by kind. The editor window's own rows are
//! `record_rows`'.

// -- Crate Imports --
pub(in crate::ui) use super::field::{Field, field_label};
use super::model::EditorModel;
use super::step_kind::{StepKind, step_kind};
use crate::ui::settings::copy::{self, RowCopy};
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::{Control, RowId, RowSpec, row};

/// A row of the editor window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum EditorRow {
    Name,
    Hotkey,
    Delete,
    /// A command's kind.
    Kind,
    /// A command's field.
    Field(Field),
    MakeRoutine,
    /// The routine runs now: the running line and its Stop.
    Running,
    /// A step of the open routine, by its place in run order, and one of its
    /// fields while it is open, under the heading of its group: what it
    /// runs, or its window.
    Step(usize),
    StepField(usize, Field),
    WhatItDoes(usize),
    ItsWindow(usize),
    /// The open step's actions, or the kind chips its "Add a step after"
    /// shows in their place.
    StepActions(usize),
    AfterChips(usize),
    /// Retry, Skip and Stop under a step the run paused on.
    Pause(usize),
    AddStep,
    /// The step or command being made, and the apps it can pick from.
    Draft,
    DraftApps,
    /// The apps matching what is typed in an app field: a step's, by its
    /// place, or the open command's.
    Apps(Option<usize>),
    /// The open windows a step's matcher can be filled from.
    Windows(usize),
    Stage,
    /// The record is no longer in the file.
    Gone,
}

pub(super) fn spec(id: RowId, words: RowCopy, control: Control) -> RowSpec {
    row(id, words, None, control)
}

pub(super) fn editor(row_kind: EditorRow, words: RowCopy, control: Control) -> RowSpec {
    spec(RowId::Editor(row_kind), words, control)
}

/// The Routines page's rows, in order: the routines and "New routine", then
/// the quick commands and "New quick command".
pub(in crate::ui) fn list_rows(model: &EditorModel) -> Vec<RowSpec> {
    let door = |index: usize, group| {
        let words = RowCopy {
            group,
            ..copy::NAMED_ITEM
        };
        spec(RowId::EditorItem(index), words, Control::Door(Page::Record))
    };
    let routines = model.routines.len();
    let mut rows: Vec<RowSpec> = (0..routines)
        .map(|index| door(index, copy::GROUP_ROUTINES))
        .collect();
    let made = super::super::rows::page_rows(Page::Commands);
    rows.extend(made.iter().filter(|spec| spec.id == RowId::NewRoutine));
    rows.extend((0..model.commands.len()).map(|index| door(routines + index, copy::GROUP_COMMANDS)));
    rows.extend(made.iter().filter(|spec| spec.id == RowId::NewCommand));
    rows
}

/// A command's fields, by its kind.
pub(in crate::ui) fn command_fields(model: &EditorModel) -> Vec<Field> {
    let Some(command) = model.open_command() else {
        return Vec::new();
    };
    let kind = command.value("kind").unwrap_or_default().to_ascii_lowercase();
    match kind.as_str() {
        "open" if step_kind(command) == StepKind::OpenApp => vec![Field::App, Field::AskFirst],
        "open" => vec![Field::Target, Field::AskFirst],
        "run" => vec![
            Field::Program,
            Field::Arguments,
            Field::Folder,
            Field::Show,
            Field::Elevated,
            Field::AskFirst,
        ],
        "action" => vec![Field::Action, Field::AskFirst],
        "search" => vec![Field::Query],
        _ => Vec::new(),
    }
}

/// A step's fields, by its kind: what it runs, then its window, then what a
/// failure does.
pub(in crate::ui) fn step_fields(model: &EditorModel, index: usize) -> Vec<Field> {
    let Some(step) = model.step(index).filter(|step| step.readable) else {
        return Vec::new();
    };
    let kind = step_kind(&step.keys);
    let mut fields = match kind {
        StepKind::OpenPath | StepKind::OpenLink => vec![Field::Target],
        StepKind::OpenApp => vec![Field::App, Field::Arguments],
        StepKind::Run => vec![
            Field::Program,
            Field::Arguments,
            Field::Folder,
            Field::Show,
            Field::Elevated,
        ],
        StepKind::Command => vec![Field::Command],
        StepKind::Action => vec![Field::Action],
        StepKind::Hive => vec![Field::Hive],
        StepKind::Wait => vec![Field::Wait],
        StepKind::Unknown => Vec::new(),
    };
    if kind.opens_window(&step.keys) {
        fields.extend([
            Field::WaitForWindow,
            Field::Timeout,
            Field::Process,
            Field::Title,
            Field::Capture,
            Field::Place,
            Field::State,
            Field::IfOpen,
        ]);
    } else if kind == StepKind::Wait && step.keys.value("wait") == Some("window") {
        fields.extend([Field::Process, Field::Title, Field::Capture]);
    }
    if !matches!(kind, StepKind::Wait | StepKind::Unknown) {
        fields.push(Field::AskFirst);
    }
    if kind != StepKind::Unknown {
        fields.push(Field::OnFailure);
    }
    fields
}

/// Whether `field` is about the window a step waits for.
pub(in crate::ui) fn is_window_field(field: Field) -> bool {
    matches!(
        field,
        Field::WaitForWindow
            | Field::Timeout
            | Field::Process
            | Field::Title
            | Field::Capture
            | Field::Place
            | Field::State
            | Field::IfOpen
    )
}

/// Whether `id` is a row of the editors built from the model.
pub(in crate::ui) fn is_editor_row(id: RowId) -> bool {
    matches!(id, RowId::EditorItem(_) | RowId::Editor(_))
}
