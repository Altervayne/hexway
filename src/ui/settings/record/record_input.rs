//! What the editor window answers beyond the settings rows: Done, the
//! header's action (Test run, Test, Bring forward) and why it waits, Esc
//! cancelling only the innermost thing open, and the keys a step row takes:
//! Up and Down between rows, Alt with them to move the step, Delete to
//! remove it and Ctrl+D to duplicate it.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::super::editor::{HiveAction, RecordOpen, StepAction};
use super::super::outcome::{SettingsAction, SettingsOutcome};
use super::super::target::Target;
use crate::locale::TextKey;

impl SettingsView {
    /// What activating Done or the header's action does; `None` for any
    /// other target.
    pub(in crate::ui) fn record_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        match target {
            Target::Done => Some(SettingsOutcome::action(SettingsAction::CloseRecord)),
            Target::HeaderAction => {
                if self.header_reason().is_some() {
                    return Some(SettingsOutcome::unchanged());
                }
                let action = match self.record_open()?.clone() {
                    RecordOpen::Hive(id) => SettingsAction::Hive(HiveAction::BringForward(id)),
                    RecordOpen::Record(section) => SettingsAction::TestRecord(section),
                    RecordOpen::NewRoutine | RecordOpen::NewCommand => return Some(SettingsOutcome::unchanged()),
                };
                Some(SettingsOutcome::action(action))
            }
            _ => None,
        }
    }

    /// Why the header's Test run waits, dimmed: the routine runs now, or it
    /// has no step yet.
    pub(in crate::ui) fn header_reason(&self) -> Option<TextKey> {
        let open = self.record_open()?;
        if !open.is_routine() {
            return None;
        }
        let editor = &self.model.editor;
        if editor.open_run().is_some_and(|run| run.running) {
            return Some(copy::ALREADY_RUNNING);
        }
        editor
            .open_routine()
            .is_none_or(|routine| routine.steps.is_empty())
            .then_some(copy::ADD_STEP_FIRST)
    }

    /// Esc in the editor window: a list, the confirm, a step being made, the
    /// kinds "Add a step after" shows, then the open step; never the window.
    /// A field being typed in is the field's own Esc.
    pub(in crate::ui) fn record_escape(&mut self) -> SettingsOutcome {
        let view = &mut self.model.editor.view;
        if view.listing.take().is_some() || view.capturing.take().is_some() || view.choosing_app.take().is_some() {
            view.filter.clear();
        } else if let Some((row, _)) = self.confirm.take() {
            self.focus = Some(Target::Button(row));
        } else if view.draft.is_some() || view.kind_change.is_some() {
            self.drop_draft();
        } else if view.after_chips.is_some() {
            view.after_chips = None;
        } else if let Some(open) = view.expanded.take() {
            let index = self
                .model
                .editor
                .open_routine()
                .and_then(|routine| routine.steps.iter().position(|step| step.keys.section == open));
            self.focus = index.map(Target::StepRow);
        } else {
            return SettingsOutcome::unchanged();
        }
        SettingsOutcome::redraw(true)
    }

    /// Drop the step being made, or a command's change of kind; a new
    /// quick command keeps its field, which is the whole of it.
    pub(in crate::ui) fn drop_draft(&mut self) {
        let view = &mut self.model.editor.view;
        if view.window == Some(RecordOpen::NewCommand) && view.selected.is_none() {
            return;
        }
        view.draft = None;
        view.kind_change = None;
        view.insert_after = None;
    }

    /// Up or Down on the step row at `index`: the next row's focus, or with
    /// Alt the step moved.
    pub(in crate::ui) fn step_row_key(&mut self, index: usize, down: bool, alt: bool) -> SettingsOutcome {
        let count = self.model.editor.open_routine().map_or(0, |routine| routine.steps.len());
        if alt {
            let action = if down { StepAction::Down } else { StepAction::Up };
            let to = if down { index + 1 } else { index.wrapping_sub(1) };
            if to >= count {
                return SettingsOutcome::unchanged();
            }
            let outcome = self.step_action(index, action);
            self.focus = Some(Target::StepRow(to));
            return outcome;
        }
        let next = if down { (index + 1).min(count.saturating_sub(1)) } else { index.saturating_sub(1) };
        self.focus = Some(Target::StepRow(next));
        SettingsOutcome::redraw(true)
    }

    /// Delete or Ctrl+D on a step row: remove it, with Undo on the status
    /// line, or duplicate it.
    pub fn step_row_command(&mut self, duplicate: bool) -> SettingsOutcome {
        let Some(Target::StepRow(index)) = self.focus.filter(|_| self.field.is_none()) else {
            return SettingsOutcome::unchanged();
        };
        let action = if duplicate { StepAction::Duplicate } else { StepAction::Remove };
        self.step_action(index, action)
    }
}
