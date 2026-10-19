//! What the editors' controls do: an item opens in the editor, "New routine"
//! makes one at once, "New quick command" and "+ Add a step" start what is
//! being made, a step's glyph buttons move, copy, remove or open it, a pick
//! or a zone changes it, and a field applies on Enter or when it loses the
//! focus. Every change goes back to the application as one record edit.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::draft_edits::wait_step;
use super::edits::{
    Change, option_change, place_step_label, text_change, toggle_change, unplace_change,
};
use super::model::DraftKind;
use super::rows::{EditorRow, Field};
use super::zones::TEMPLATES;
use crate::config::RecordEdit;
use crate::ui::copy::Phrase;
use crate::ui::settings::SettingsView;
use crate::ui::settings::copy;
use crate::ui::settings::outcome::{SettingsAction, SettingsOutcome, StepRow};
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::start::{Arming, PathKind};

/// The step kinds "+ Add a step" offers, in its chips' order.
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
    pub(super) fn record(
        &mut self,
        change: Option<Change>,
        row: Option<RowId>,
        announce: bool,
    ) -> SettingsOutcome {
        match change {
            Some((edit, label)) => SettingsOutcome::action(SettingsAction::Record {
                edit,
                label,
                coalesce: row.map(StepRow),
                announce,
                pin_page: None,
                for_terminal: false,
            }),
            None => SettingsOutcome::redraw(true),
        }
    }

    /// What activating an editor target does; `None` for a target that is
    /// not the editors'.
    pub(in crate::ui) fn editor_activate(
        &mut self,
        target: Target,
        began: Instant,
    ) -> Option<SettingsOutcome> {
        let catalog = self.catalog;
        let outcome = match target {
            Target::Button(RowId::EditorItem(index)) => {
                let section = self.model.editor.items().nth(index)?.section.clone();
                self.open_record(&section);
                SettingsOutcome::redraw(true)
            }
            Target::Button(RowId::NewRoutine) => {
                let name = catalog.text(copy::NEW_ROUTINE_NAME).to_owned();
                let pin_page = self.model.editor.view.pin_page.take();
                SettingsOutcome::action(SettingsAction::Record {
                    edit: RecordEdit::NewRoutine { name },
                    label: Phrase::new(copy::STEP_NEW_ROUTINE),
                    coalesce: None,
                    announce: false,
                    pin_page,
                    for_terminal: false,
                })
            }
            Target::Button(RowId::NewCommand) => {
                let pin_page = self.model.editor.view.pin_page;
                self.begin_command_draft(pin_page);
                SettingsOutcome::redraw(true)
            }
            Target::Button(RowId::Editor(EditorRow::TestRun)) => {
                let section = self.model.editor.view.selected.clone()?;
                SettingsOutcome::action(SettingsAction::TestRecord(section))
            }
            Target::Button(RowId::Editor(EditorRow::MakeRoutine)) => {
                let command = self.model.editor.view.selected.clone()?;
                let name = super::words::open_name(&self.model.editor, catalog);
                let change = (
                    RecordEdit::CommandToRoutine { command },
                    Phrase::new(copy::STEP_MAKE_ROUTINE).with("name", name),
                );
                self.record(Some(change), None, false)
            }
            Target::Button(row @ RowId::Editor(EditorRow::Delete)) => {
                self.confirm = Some((row, Arming::begin(Instant::now(), false)));
                self.focus = Some(Target::ConfirmNo(row));
                self.focus_visible = true;
                SettingsOutcome::redraw(true)
            }
            Target::ConfirmYes(row @ RowId::Editor(EditorRow::Delete)) => {
                let armed = self.confirm.as_ref().is_some_and(|(confirming, arming)| {
                    *confirming == row && arming.is_armed(began)
                });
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
            Target::Choice(row, index) => self.choose(row, index),
            Target::StepAction(index, action) => self.step_action(index, action),
            Target::KindChip(index) => match KIND_DRAFTS.get(index).copied()? {
                Some(draft) => {
                    self.model.editor.view.draft = Some(draft);
                    // The step being made scrolls into view, clear of the
                    // status line.
                    self.pending_row = Some(RowId::Editor(EditorRow::Draft));
                    if draft.picks() {
                        SettingsOutcome::redraw(true)
                    } else {
                        self.begin_field(Some(RowId::Editor(EditorRow::Draft)))
                    }
                }
                None => {
                    let change = wait_step(&self.model.editor, catalog);
                    self.record(change, None, false)
                }
            },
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
                    label: place_step_label(&self.model.editor, catalog),
                    coalesce: Some(StepRow(row)),
                })
            }
            Target::Unplace => {
                let (index, _) = self.model.editor.expanded_step()?;
                let change = unplace_change(&self.model.editor, index, catalog);
                self.record(change, None, false)
            }
            Target::Browse(row) => {
                let kind = match row {
                    RowId::Editor(
                        EditorRow::Field(Field::Folder) | EditorRow::StepField(_, Field::Folder),
                    ) => PathKind::Folder,
                    _ => PathKind::File,
                };
                SettingsOutcome::action(SettingsAction::Browse {
                    row: StepRow(row),
                    kind,
                })
            }
            Target::Segment(RowId::Editor(EditorRow::Kind), index) => self.choose_kind(index),
            Target::Segment(row @ RowId::Editor(_), index) => {
                let change = option_change(&self.model.editor, row, index, catalog);
                self.record(change, Some(row), false)
            }
            Target::Toggle(row @ RowId::Editor(_)) => {
                let change = toggle_change(&self.model.editor, row, catalog);
                self.record(change, Some(row), false)
            }
            _ => return None,
        };
        Some(outcome)
    }

    /// Open `section` in the editor, nothing expanded or being made.
    pub fn open_record(&mut self, section: &str) {
        let view = &mut self.model.editor.view;
        view.selected = Some(section.to_owned());
        view.expanded = None;
        view.draft = None;
        view.kind_change = None;
        view.capturing = None;
    }

    /// Start a new quick command, landing as a tile on `pin_page` once whole
    /// when Start asked for it.
    pub fn begin_command_draft(&mut self, pin_page: Option<usize>) {
        let view = &mut self.model.editor.view;
        view.selected = None;
        view.expanded = None;
        view.kind_change = None;
        view.draft = Some(DraftKind::Command(0));
        view.pin_page = pin_page;
        view.for_terminal = false;
        self.pending_row = Some(RowId::Editor(EditorRow::Draft));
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

    /// Apply a field of the editors: the draft finishes, any other changes
    /// its record.
    pub(in crate::ui) fn apply_editor_field(
        &mut self,
        row: RowId,
        text: &str,
    ) -> Option<SettingsOutcome> {
        if row == RowId::Editor(EditorRow::Draft) {
            let draft = self.model.editor.view.draft;
            if draft == Some(DraftKind::OpenApp) {
                return None;
            }
            return Some(self.finish_draft(text.to_owned()));
        }
        if let RowId::Editor(EditorRow::Field(Field::App) | EditorRow::StepField(_, Field::App)) =
            row
        {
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
