//! The editor window's rows for a routine or a quick command, built from the
//! model. A routine: the running line while it runs, its name and shortcut,
//! its steps (the open one with its fields under "What it does" and "Its
//! window", then its actions, or the kind chips its "Add a step after"
//! shows), a paused step's answers, the step being made, "Add a step", the
//! layout whenever a step places a window, and Delete once it is written. A
//! command: its name, what it does and its fields, "Make it a routine" and
//! Delete; a new one, its kind and the field that makes it whole.

// -- Crate Imports --
use super::model::{DraftKind, EditorModel};
use super::rows::{EditorRow, Field, command_fields, editor, is_window_field, step_fields};
use super::step_kind::step_kind;
use crate::ui::settings::copy;
use crate::ui::settings::rows::{Control, RowSpec};

/// The editor window's rows, in order.
pub(in crate::ui) fn record_rows(model: &EditorModel) -> Vec<RowSpec> {
    if model.view.gone {
        return vec![editor(EditorRow::Gone, copy::NAMED_STEP, Control::Note)];
    }
    match &model.view.window {
        Some(open) if open.is_routine() => routine_rows(model),
        _ => command_rows(model),
    }
}

/// The step a run of the open routine paused on.
pub(in crate::ui) fn paused_step(model: &EditorModel) -> Option<usize> {
    model.open_run().filter(|run| run.running && run.paused.is_some()).map(|run| run.at)
}

/// Whether a step of the open routine places its window.
pub(in crate::ui) fn places_a_window(model: &EditorModel) -> bool {
    model.open_routine().is_some_and(|routine| {
        routine.steps.iter().any(|step| {
            step.readable && step_kind(&step.keys).opens_window(&step.keys) && step.keys.value("zone").is_some()
        })
    })
}

fn routine_rows(model: &EditorModel) -> Vec<RowSpec> {
    let mut rows = Vec::new();
    if model.open_run().is_some_and(|run| run.running) {
        rows.push(editor(EditorRow::Running, copy::RUNNING, Control::Button(copy::STOP_BUTTON)));
    }
    rows.push(editor(EditorRow::Name, copy::NAME, Control::TextField));
    rows.push(editor(EditorRow::Hotkey, copy::ROUTINE_HOTKEY, Control::Hotkey));
    let steps = model.open_routine().map_or(0, |routine| routine.steps.len());
    let paused = paused_step(model);
    for index in 0..steps {
        rows.push(editor(EditorRow::Step(index), copy::NAMED_STEP, Control::StepHead));
        if paused == Some(index) {
            rows.push(editor(EditorRow::Pause(index), copy::NAMED_STEP, Control::StepActions));
        }
        let Some(section) = model.step(index).map(|step| step.keys.section.clone()) else {
            continue;
        };
        if model.view.expanded.as_deref() == Some(section.as_str()) {
            push_open_step(model, index, &section, &mut rows);
        }
    }
    if model.view.insert_after.is_none() {
        push_draft(model, &mut rows);
    }
    rows.push(editor(EditorRow::AddStep, copy::ADD_STEP, Control::KindChips));
    if places_a_window(model) {
        rows.push(editor(EditorRow::Stage, copy::STAGE, Control::LayoutStage));
    }
    if model.view.selected.is_some() {
        let delete = Control::Confirm(copy::DELETE_BUTTON);
        rows.push(editor(EditorRow::Delete, copy::DELETE_ROUTINE, delete));
    }
    rows
}

/// The open step's fields under their groups' headings, then its actions,
/// or the kind chips and the step being made after it.
fn push_open_step(model: &EditorModel, index: usize, section: &str, rows: &mut Vec<RowSpec>) {
    rows.push(editor(EditorRow::WhatItDoes(index), copy::WHAT_IT_DOES, Control::Note));
    let mut window_said = false;
    for field in step_fields(model, index) {
        if is_window_field(field) && !window_said {
            rows.push(editor(EditorRow::ItsWindow(index), copy::ITS_WINDOW, Control::Note));
            window_said = true;
        }
        rows.push(editor(EditorRow::StepField(index, field), field.words(true), field.control()));
        if field == Field::App && model.chooses_app(section) {
            rows.push(editor(EditorRow::Apps(Some(index)), copy::NAMED_STEP, Control::Choices));
        }
        if field == Field::Capture && model.view.capturing.as_deref() == Some(section) {
            rows.push(editor(EditorRow::Windows(index), copy::NAMED_STEP, Control::Choices));
        }
    }
    if model.view.after_chips.as_deref() == Some(section) {
        rows.push(editor(EditorRow::AfterChips(index), copy::AFTER_CHIPS, Control::KindChips));
    } else {
        rows.push(editor(EditorRow::StepActions(index), copy::NAMED_STEP, Control::StepActions));
    }
    if model.view.insert_after.as_deref() == Some(section) {
        push_draft(model, rows);
    }
}

fn command_rows(model: &EditorModel) -> Vec<RowSpec> {
    let mut rows = Vec::new();
    let open = model.open_command().is_some();
    if open {
        rows.push(editor(EditorRow::Name, copy::COMMAND_NAME, Control::TextField));
    }
    rows.push(editor(EditorRow::Kind, copy::KIND, Control::Segmented(copy::KIND_CHOICES)));
    if !open || model.view.kind_change.is_some() {
        push_draft(model, &mut rows);
        return rows;
    }
    let section = model.view.selected.clone().unwrap_or_default();
    for field in command_fields(model) {
        rows.push(editor(EditorRow::Field(field), field.words(false), field.control()));
        if field == Field::App && model.chooses_app(&section) {
            rows.push(editor(EditorRow::Apps(None), copy::NAMED_STEP, Control::Choices));
        }
    }
    let make = Control::Button(copy::MAKE_ROUTINE_BUTTON);
    rows.push(editor(EditorRow::MakeRoutine, copy::MAKE_ROUTINE, make));
    let delete = Control::Confirm(copy::DELETE_BUTTON);
    rows.push(editor(EditorRow::Delete, copy::DELETE_COMMAND, delete));
    rows
}

/// The draft's row, and the apps it can pick from.
fn push_draft(model: &EditorModel, rows: &mut Vec<RowSpec>) {
    let Some(draft) = model.view.draft.or(model.view.kind_change.map(DraftKind::Command)) else {
        return;
    };
    let control = if draft.picks() { Control::Choices } else { Control::TextField };
    let words = match draft {
        DraftKind::Command(_) => copy::COMMAND_DRAFT,
        _ => copy::DRAFT,
    };
    rows.push(editor(EditorRow::Draft, words, control));
    if draft == DraftKind::OpenApp {
        rows.push(editor(EditorRow::DraftApps, copy::NAMED_STEP, Control::Choices));
    }
}
