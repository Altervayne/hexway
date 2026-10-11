//! The Commands and routines page's rows, built from the model: the list of
//! routines and commands with "New routine" and "New quick command", then the
//! open record's editor. A routine shows its header, its steps (the expanded
//! one with its fields), "+ Add a step", the step being made, and the layout
//! stage; a command shows its header and the fields of its kind. Each row is
//! an ordinary settings row, so layout, focus and drawing are the window's.

// -- Crate Imports --
pub(in crate::ui) use super::field::{Field, field_label};
use super::model::{DraftKind, EditorModel};
use super::step_kind::{StepKind, step_kind};
use crate::ui::settings::copy::{self, RowCopy};
use crate::ui::settings::rows::{Control, RowId, RowSpec, row};

/// A row of the open record's editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum EditorRow {
    Name,
    Hotkey,
    TestRun,
    Delete,
    /// A command's kind.
    Kind,
    /// A command's field.
    Field(Field),
    MakeRoutine,
    /// A step of the open routine, by its place in run order, and one of its
    /// fields while it is expanded.
    Step(usize),
    StepField(usize, Field),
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
}

/// The row of `id` on the Commands and routines page.
fn spec(id: RowId, words: RowCopy, control: Control) -> RowSpec {
    row(id, words, None, control)
}

fn editor(row_kind: EditorRow, words: RowCopy, control: Control) -> RowSpec {
    spec(RowId::Editor(row_kind), words, control)
}

/// The page's rows, in order.
pub(in crate::ui) fn editor_rows(model: &EditorModel) -> Vec<RowSpec> {
    let mut rows: Vec<RowSpec> = (0..model.items().count())
        .map(|index| {
            spec(
                RowId::EditorItem(index),
                copy::NAMED_ITEM,
                Control::Button(copy::EDIT_BUTTON),
            )
        })
        .collect();
    rows.extend(super::super::rows::page_rows(
        super::super::pages::Page::Commands,
    ));
    if let Some(routine) = model.open_routine() {
        rows.push(editor(EditorRow::Name, copy::NAME, Control::TextField));
        rows.push(editor(
            EditorRow::Hotkey,
            copy::ROUTINE_HOTKEY,
            Control::Hotkey,
        ));
        let test = Control::Button(copy::TEST_RUN_BUTTON);
        rows.push(editor(EditorRow::TestRun, copy::TEST_RUN, test));
        let delete = Control::Confirm(copy::DELETE_BUTTON);
        rows.push(editor(EditorRow::Delete, copy::DELETE_ROUTINE, delete));
        for (index, step) in routine.steps.iter().enumerate() {
            rows.push(editor(
                EditorRow::Step(index),
                copy::NAMED_STEP,
                Control::StepActions,
            ));
            if model.view.expanded.as_deref() == Some(step.keys.section.as_str()) {
                for field in step_fields(model, index) {
                    let row_kind = EditorRow::StepField(index, field);
                    rows.push(editor(row_kind, field.words(true), field.control()));
                    if field == Field::App && model.chooses_app(&step.keys.section) {
                        let apps = EditorRow::Apps(Some(index));
                        rows.push(editor(apps, copy::NAMED_STEP, Control::Choices));
                    }
                    if field == Field::Capture
                        && model.view.capturing.as_deref() == Some(step.keys.section.as_str())
                    {
                        let windows = EditorRow::Windows(index);
                        rows.push(editor(windows, copy::NAMED_STEP, Control::Choices));
                    }
                }
            }
        }
        rows.push(editor(
            EditorRow::AddStep,
            copy::ADD_STEP,
            Control::KindChips,
        ));
        push_draft(model, &mut rows);
        let placed = model
            .expanded_step()
            .is_some_and(|(index, _)| step_fields(model, index).contains(&Field::Place));
        if placed {
            rows.push(editor(EditorRow::Stage, copy::STAGE, Control::LayoutStage));
        }
    } else if model.open_command().is_some() || model.view.draft.is_some() {
        if model.open_command().is_some() {
            rows.push(editor(
                EditorRow::Name,
                copy::COMMAND_NAME,
                Control::TextField,
            ));
        }
        let kinds = Control::Segmented(copy::KIND_CHOICES);
        rows.push(editor(EditorRow::Kind, copy::KIND, kinds));
        if model.open_command().is_some() && model.view.kind_change.is_none() {
            let section = model.view.selected.clone().unwrap_or_default();
            for field in command_fields(model) {
                rows.push(editor(
                    EditorRow::Field(field),
                    field.words(false),
                    field.control(),
                ));
                if field == Field::App && model.chooses_app(&section) {
                    let apps = EditorRow::Apps(None);
                    rows.push(editor(apps, copy::NAMED_STEP, Control::Choices));
                }
            }
            let test = Control::Button(copy::TEST_BUTTON);
            rows.push(editor(EditorRow::TestRun, copy::TEST_COMMAND, test));
            let make = Control::Button(copy::MAKE_ROUTINE_BUTTON);
            rows.push(editor(EditorRow::MakeRoutine, copy::MAKE_ROUTINE, make));
            let delete = Control::Confirm(copy::DELETE_BUTTON);
            rows.push(editor(EditorRow::Delete, copy::DELETE_COMMAND, delete));
        } else {
            push_draft(model, &mut rows);
        }
    }
    rows
}

/// The draft's row, and the apps it can pick from.
fn push_draft(model: &EditorModel, rows: &mut Vec<RowSpec>) {
    let Some(draft) = model
        .view
        .draft
        .or(model.view.kind_change.map(DraftKind::Command))
    else {
        return;
    };
    let control = if draft.picks() {
        Control::Choices
    } else {
        Control::TextField
    };
    let words = if model.open_routine().is_some() {
        copy::DRAFT
    } else {
        copy::COMMAND_DRAFT
    };
    rows.push(editor(EditorRow::Draft, words, control));
    if draft == DraftKind::OpenApp {
        rows.push(editor(
            EditorRow::DraftApps,
            copy::NAMED_STEP,
            Control::Choices,
        ));
    }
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

/// Whether `id` is a row of the Commands and routines page built from the
/// model.
pub(in crate::ui) fn is_editor_row(id: RowId) -> bool {
    matches!(id, RowId::EditorItem(_) | RowId::Editor(_))
}
