//! What the editors' controls do: a door on the Routines page opens its
//! record in the editor window, "New routine" and "New quick command" open
//! one not written yet, a step's row opens or closes it, its actions move,
//! copy or remove it or show the kinds a step after it starts from, the
//! kind chips start what is being made (at the end, or after the open
//! step), a pick or a zone changes it, a paused run's answers go to the run,
//! and a field applies on Enter or when it loses the focus. Every change
//! goes back to the application as one record edit.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::draft_edits::wait_keys;
use super::draw_steps::COMMAND_CHIP;
use super::edits::{Change, option_change, place_step_label, text_change, toggle_change, unplace_change};
use super::model::DraftKind;
use super::record_open::{RecordOpen, RecordRequest};
use super::rows::{EditorRow, Field};
use super::zones::TEMPLATES;
use crate::ui::settings::SettingsView;
use crate::ui::settings::outcome::{RunAnswer, SettingsAction, SettingsOutcome, StepRow};
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::start::{Arming, PathKind};

/// The step kinds "Add a step" offers, in its chips' order.
const KIND_DRAFTS: [Option<DraftKind>; 7] = [
    Some(DraftKind::OpenPath),
    Some(DraftKind::OpenApp),
    Some(DraftKind::Run),
    Some(DraftKind::StepCommand),
    Some(DraftKind::StepAction),
    Some(DraftKind::StepHive),
    None,
];

impl SettingsView {
    /// Hand `change` back as one step, joined with the row's last within a
    /// moment when `row` is given; `announce` says it with its Undo.
    pub(super) fn record(&mut self, change: Option<Change>, row: Option<RowId>, announce: bool) -> SettingsOutcome {
        match change {
            Some((edit, label)) => SettingsOutcome::action(SettingsAction::Record {
                edit,
                label,
                coalesce: row.map(StepRow),
                announce,
                pin_page: None,
                to_side: false,
                for_terminal: false,
            }),
            None => SettingsOutcome::redraw(true),
        }
    }

    /// What activating an editor target does; `None` for a target that is
    /// not the editors'.
    pub(in crate::ui) fn editor_activate(&mut self, target: Target, began: Instant) -> Option<SettingsOutcome> {
        if let Some(outcome) = self.record_activate(target).or_else(|| self.hive_activate(target, began)) {
            return Some(outcome);
        }
        let open = |request| SettingsOutcome::action(SettingsAction::OpenRecord(request));
        let outcome = match target {
            Target::Button(RowId::EditorItem(index)) => {
                let section = self.model.editor.items().nth(index)?.section.clone();
                open(RecordRequest::of(RecordOpen::Record(section)))
            }
            Target::Button(RowId::NewRoutine) => open(RecordRequest {
                pin_page: self.model.editor.view.pin_page.take(),
                to_side: std::mem::take(&mut self.model.editor.view.to_side),
                ..RecordRequest::of(RecordOpen::NewRoutine)
            }),
            Target::Button(RowId::NewCommand) => open(RecordRequest {
                pin_page: self.model.editor.view.pin_page.take(),
                to_side: std::mem::take(&mut self.model.editor.view.to_side),
                ..RecordRequest::of(RecordOpen::NewCommand)
            }),
            Target::Button(RowId::Editor(EditorRow::MakeRoutine)) => {
                let command = self.model.editor.view.selected.clone()?;
                let name = super::words::open_name(&self.model.editor, self.catalog);
                let change = (
                    crate::config::RecordEdit::CommandToRoutine { command },
                    crate::ui::copy::Phrase::new(crate::ui::settings::copy::STEP_MAKE_ROUTINE).with("name", name),
                );
                self.record(Some(change), None, false)
            }
            Target::Button(row @ RowId::Editor(EditorRow::Delete)) => {
                if super::words::row_reason(&self.model.editor, row, self.catalog).is_some() {
                    return Some(SettingsOutcome::unchanged());
                }
                self.confirm = Some((row, Arming::begin(Instant::now(), false)));
                self.focus = Some(Target::ConfirmNo(row));
                self.focus_visible = true;
                SettingsOutcome::redraw(true)
            }
            Target::ConfirmYes(row @ RowId::Editor(EditorRow::Delete)) => {
                let armed = self
                    .confirm
                    .as_ref()
                    .is_some_and(|(confirming, arming)| *confirming == row && arming.is_armed(began));
                if !armed {
                    return Some(SettingsOutcome::unchanged());
                }
                self.confirm = None;
                self.delete_open_record()
            }
            Target::Button(RowId::Editor(EditorRow::StepField(index, Field::Capture))) => {
                let section = self.model.editor.step(index)?.keys.section.clone();
                let view = &mut self.model.editor.view;
                view.capturing = match view.capturing.take() {
                    Some(open) if open == section => None,
                    _ => Some(section),
                };
                SettingsOutcome::redraw(true)
            }
            Target::Button(RowId::Editor(EditorRow::Running)) => {
                SettingsOutcome::action(SettingsAction::RunAnswer(RunAnswer::Stop))
            }
            Target::Line(RowId::Editor(EditorRow::Pause(_)), answer) => {
                let answer = [RunAnswer::Retry, RunAnswer::Skip, RunAnswer::Stop].get(answer).copied()?;
                SettingsOutcome::action(SettingsAction::RunAnswer(answer))
            }
            Target::Choice(row, index) => self.choose(row, index),
            Target::StepRow(index) => self.toggle_step(index),
            Target::StepAction(index, action) => self.step_action(index, action),
            Target::KindChip(index) => self.kind_chip(index, None)?,
            Target::AfterChip(index) => {
                let after = self.model.editor.view.after_chips.clone();
                self.kind_chip(index, after)?
            }
            Target::Template(index) if index < TEMPLATES.len() => {
                self.model.editor.view.stage_template = index;
                SettingsOutcome::redraw(true)
            }
            Target::Zone(screen, zone) => {
                let (index, _) = self.model.editor.expanded_step()?;
                let template = TEMPLATES.get(self.model.editor.view.stage_template)?;
                let zone = *template.get(zone)?;
                let main = self.model.screens.get(screen)?.bar.is_main;
                let step = self.model.editor.step(index)?.keys.section.clone();
                let row = RowId::Editor(EditorRow::StepField(index, Field::Place));
                SettingsOutcome::action(SettingsAction::PlaceStep {
                    step,
                    zone: zone.to_owned(),
                    screen: (!main).then_some(screen),
                    label: place_step_label(&self.model.editor, self.catalog),
                    coalesce: Some(StepRow(row)),
                })
            }
            Target::Unplace => {
                let (index, _) = self.model.editor.expanded_step()?;
                let change = unplace_change(&self.model.editor, index, self.catalog);
                self.record(change, None, false)
            }
            Target::Browse(row) => {
                let kind = match row {
                    RowId::Editor(EditorRow::Field(Field::Folder) | EditorRow::StepField(_, Field::Folder)) => {
                        PathKind::Folder
                    }
                    _ => PathKind::File,
                };
                SettingsOutcome::action(SettingsAction::Browse { row: StepRow(row), kind })
            }
            Target::Segment(RowId::Editor(EditorRow::Kind), index) => self.choose_kind(index),
            Target::Segment(row @ RowId::Editor(_), index) => {
                let change = option_change(&self.model.editor, row, index, self.catalog);
                self.record(change, Some(row), false)
            }
            Target::Toggle(row @ RowId::Editor(_)) => {
                let change = toggle_change(&self.model.editor, row, self.catalog);
                self.record(change, Some(row), false)
            }
            _ => return None,
        };
        Some(outcome)
    }

    /// A kind chip: the step it starts lands after the step `after` names,
    /// or at the end. A wait is written at once; the Quick command chip
    /// answers nothing while no quick command can run.
    fn kind_chip(&mut self, index: usize, after: Option<String>) -> Option<SettingsOutcome> {
        if index == COMMAND_CHIP && self.model.editor.runnable_commands().is_empty() {
            return Some(SettingsOutcome::unchanged());
        }
        let draft = *KIND_DRAFTS.get(index)?;
        let view = &mut self.model.editor.view;
        view.after_chips = None;
        view.insert_after = after;
        view.capturing = None;
        match draft {
            Some(draft) => {
                view.draft = Some(draft);
                // The step being made scrolls into view, clear of the foot.
                self.pending_row = Some(RowId::Editor(EditorRow::Draft));
                Some(if draft.picks() {
                    SettingsOutcome::redraw(true)
                } else {
                    self.begin_field(Some(RowId::Editor(EditorRow::Draft)))
                })
            }
            None => {
                view.draft = None;
                Some(self.add_step_keys(wait_keys()))
            }
        }
    }

    /// Open the step at `index` in place, or close it: one open at a time. A
    /// step being made and an open list go with it.
    pub(in crate::ui) fn toggle_step(&mut self, index: usize) -> SettingsOutcome {
        let Some(step) = self.model.editor.step(index) else {
            return SettingsOutcome::unchanged();
        };
        let section = step.keys.section.clone();
        let template = super::zones::template_of(step.keys.value("zone"));
        let view = &mut self.model.editor.view;
        view.draft = None;
        view.insert_after = None;
        view.after_chips = None;
        view.capturing = None;
        view.expanded = match view.expanded.take() {
            Some(open) if open == section => None,
            _ => {
                view.stage_template = template;
                Some(section)
            }
        };
        self.focus = Some(Target::StepRow(index));
        SettingsOutcome::redraw(true)
    }

    /// The path the Open dialog picked for the field of `row`, applied as if
    /// typed there.
    pub fn browsed(&mut self, row: StepRow, path: &str) -> SettingsOutcome {
        let StepRow(row) = row;
        if row == RowId::Editor(EditorRow::Draft) {
            return self.finish_draft(path.to_owned());
        }
        let change = text_change(&self.model.editor, row, path, self.catalog);
        self.record(change, None, false)
    }

    /// Apply a field of the editors: the draft finishes, a new routine's name
    /// writes it, any other changes its record.
    pub(in crate::ui) fn apply_editor_field(&mut self, row: RowId, text: &str) -> Option<SettingsOutcome> {
        if row == RowId::Editor(EditorRow::Draft) {
            let draft = self.model.editor.view.draft;
            if draft == Some(DraftKind::OpenApp) {
                return None;
            }
            return Some(self.finish_draft(text.to_owned()));
        }
        if row == RowId::Editor(EditorRow::Name) && self.model.editor.view.selected.is_none() {
            return self.write_routine(text, None);
        }
        if let RowId::Editor(EditorRow::Field(Field::App) | EditorRow::StepField(_, Field::App)) = row {
            // An app is picked from the list, which typing filters; a typed
            // path or link opens that instead.
            if !super::step_kind::names_a_path(text.trim()) {
                return None;
            }
            let view = &mut self.model.editor.view;
            view.choosing_app = None;
            view.filter.clear();
        }
        let shown = super::values::editor_text(&self.model.editor, row);
        if shown == text.trim() {
            return None;
        }
        let change = text_change(&self.model.editor, row, text, self.catalog)?;
        Some(self.record(Some(change), Some(row), false))
    }
}
