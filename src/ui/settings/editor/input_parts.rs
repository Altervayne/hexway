//! The editors' inputs that finish or reshape what is open: the step or
//! command being made finished by a typed text or a pick (a new routine's
//! first step writing the routine first), a command's kind choice, an open
//! step's actions, and deleting the open record.

// -- Crate Imports --
use super::draft_edits::{add_step_change, draft_change, draft_keys, draft_pick};
use super::draw_steps::StepAction;
use super::edits::{app_change, choice_change};
use super::model::DraftKind;
use super::rows::EditorRow;
use crate::config::RecordEdit;
use crate::ui::copy::Phrase;
use crate::ui::settings::SettingsView;
use crate::ui::settings::copy;
use crate::ui::settings::outcome::{SettingsAction, SettingsOutcome};
use crate::ui::settings::rows::RowId;

impl SettingsView {
    /// Finish the step or command being made with `value`; the first step of
    /// a routine not written yet writes the routine first.
    pub(super) fn finish_draft(&mut self, value: String) -> SettingsOutcome {
        let editor = &self.model.editor;
        if let (Some(draft), None) = (editor.view.draft, editor.view.selected.as_ref()) {
            if !matches!(draft, DraftKind::Command(_)) && !value.trim().is_empty() {
                self.model.editor.view.draft = None;
                return self.add_step_keys(draft_keys(draft, value.trim().to_owned()));
            }
        }
        let Some((edit, label)) = draft_change(&self.model.editor, value, self.catalog) else {
            return SettingsOutcome::redraw(true);
        };
        let view = &mut self.model.editor.view;
        let made = matches!(edit, RecordEdit::NewCommand { .. });
        // Kept, so a command written again after Undo lands where asked.
        let pin_page = made.then_some(view.pin_page).flatten();
        let to_side = made && view.to_side;
        let for_terminal = made && view.for_terminal;
        view.draft = None;
        view.kind_change = None;
        SettingsOutcome::action(SettingsAction::Record {
            edit,
            label,
            coalesce: None,
            announce: false,
            pin_page,
            to_side,
            for_terminal,
        })
    }

    /// A pick from a list: what is being made, or a field of the record.
    pub(super) fn choose(&mut self, row: RowId, index: usize) -> SettingsOutcome {
        if matches!(row, RowId::Editor(EditorRow::Draft | EditorRow::DraftApps)) {
            let listed = self.listed_app(index);
            return match draft_pick(&self.model.editor, index, listed) {
                Some(value) => {
                    self.field = None;
                    self.finish_draft(value)
                }
                None => SettingsOutcome::redraw(true),
            };
        }
        if let RowId::Editor(EditorRow::Windows(_)) = row {
            self.model.editor.view.capturing = None;
        }
        if let RowId::Editor(EditorRow::Apps(_)) = row {
            self.field = None;
            let change = self
                .listed_app(index)
                .and_then(|app| app_change(&self.model.editor, row, &app, self.catalog));
            let view = &mut self.model.editor.view;
            view.choosing_app = None;
            view.filter.clear();
            return self.record(change, Some(row), false);
        }
        let change = choice_change(&self.model.editor, row, index, self.catalog);
        self.record(change, Some(row), false)
    }

    /// The app at `index` of the apps list as last drawn, by parsing name,
    /// so a pick names the app seen even if the list changed since; before
    /// any drawing, of the apps matching what is typed.
    fn listed_app(&self, index: usize) -> Option<String> {
        if let Some(drawn) = &self.listed_apps {
            return drawn.get(index).cloned();
        }
        let editor = &self.model.editor;
        let apps = super::draw_choices::matching_apps(editor, &editor.view.filter);
        apps.get(index).map(|app| app.parsing_name.clone())
    }

    /// A command's kind choice: a new command's kind, or a kind change that
    /// stays a draft until its first field is filled.
    pub(super) fn choose_kind(&mut self, index: usize) -> SettingsOutcome {
        let view = &mut self.model.editor.view;
        if let Some(DraftKind::Command(_)) = view.draft {
            view.draft = Some(DraftKind::Command(index));
        } else {
            let current = self
                .model
                .editor
                .open_command()
                .and_then(|command| command.value("kind"))
                .and_then(|kind| {
                    super::values::COMMAND_KINDS
                        .iter()
                        .position(|held| held.eq_ignore_ascii_case(kind))
                });
            let view = &mut self.model.editor.view;
            view.kind_change = (current != Some(index)).then_some(index);
        }
        let picks = DraftKind::Command(index).picks();
        if picks
            || self.model.editor.view.kind_change.is_none()
                && self.model.editor.view.draft.is_none()
        {
            SettingsOutcome::redraw(true)
        } else {
            self.begin_field(Some(RowId::Editor(EditorRow::Draft)))
        }
    }

    /// An open step's action, by its button or its key.
    pub(in crate::ui) fn step_action(&mut self, index: usize, action: StepAction) -> SettingsOutcome {
        let Some(step) = self.model.editor.step(index) else {
            return SettingsOutcome::unchanged();
        };
        let step = step.keys.section.clone();
        let Some(routine) = self.model.editor.view.selected.clone() else {
            return SettingsOutcome::unchanged();
        };
        let name = super::words::open_name(&self.model.editor, self.catalog);
        let (edit, key, announce) = match action {
            StepAction::AddAfter => {
                let view = &mut self.model.editor.view;
                view.draft = None;
                view.insert_after = None;
                view.after_chips = Some(step);
                return SettingsOutcome::redraw(true);
            }
            StepAction::Up | StepAction::Down => (
                RecordEdit::MoveStep {
                    routine,
                    step,
                    down: action == StepAction::Down,
                },
                copy::STEP_MOVE,
                false,
            ),
            StepAction::Duplicate => (
                RecordEdit::DuplicateStep { routine, step },
                copy::STEP_DUPLICATE,
                false,
            ),
            StepAction::Remove => (
                RecordEdit::RemoveStep { routine, step },
                copy::STEP_REMOVE,
                true,
            ),
        };
        self.record(
            Some((edit, Phrase::new(key).with("name", name))),
            None,
            announce,
        )
    }

    /// Add a whole step of `keys`: to the open routine, after the step its
    /// chips were under or at the end; to a routine not written yet, which
    /// is written first, under the name it shows.
    pub(super) fn add_step_keys(&mut self, keys: Vec<(String, String)>) -> SettingsOutcome {
        if self.model.editor.open_routine().is_some() {
            let change = add_step_change(&self.model.editor, keys, self.catalog);
            return self.record(change, None, false);
        }
        let name = self.catalog.text(copy::NEW_ROUTINE_NAME).to_owned();
        self.write_routine(&name, Some(keys)).unwrap_or_else(|| SettingsOutcome::redraw(true))
    }

    /// Write the routine not written yet, named `text`, with its first step
    /// when one makes it. A name never typed in, whatever the language now,
    /// writes nothing alone. The tile's page is kept, so the routine written
    /// again after Undo lands there too.
    pub(super) fn write_routine(&mut self, text: &str, first_step: Option<Vec<(String, String)>>) -> Option<SettingsOutcome> {
        let unnamed = self.catalog.text(copy::NEW_ROUTINE_NAME);
        let name = text.trim();
        if first_step.is_none() && (name.is_empty() || !self.model.editor.view.named) {
            return None;
        }
        let name = if name.is_empty() { unnamed } else { name };
        Some(SettingsOutcome::action(SettingsAction::WriteRoutine {
            name: name.to_owned(),
            first_step,
            pin_page: self.model.editor.view.pin_page,
            to_side: self.model.editor.view.to_side,
        }))
    }

    /// Delete the open routine or command, after its confirm.
    pub(super) fn delete_open_record(&mut self) -> SettingsOutcome {
        let Some(section) = self.model.editor.view.selected.clone() else {
            return SettingsOutcome::redraw(true);
        };
        let name = super::words::open_name(&self.model.editor, self.catalog);
        let edit = if section.starts_with("routine.") {
            RecordEdit::DeleteRoutine { routine: section }
        } else {
            RecordEdit::DeleteCommand { command: section }
        };
        let label = Phrase::new(copy::STEP_DELETE).with("name", name);
        self.record(Some((edit, label)), None, true)
    }
}
