//! The bar's own history: pin and hive edits, apart from Start's. A hive edit
//! commits as one step and says so on the chip, whose Undo walks back exactly
//! that step, only while it is still the newest, against the file as it is
//! now; a change made since by hand or from elsewhere is kept, and said. An
//! edit that changed nothing says nothing and offers no Undo. Screen records
//! a capture made stay out of every step.

// -- Crate Imports --
use super::AppState;
use super::hive_state::LineUndo;
use crate::config::{Step, StepDirection, StoreOperation, plan_step};

impl AppState {
    /// Commit a hive edit as one step of the bar's history, and say `line`
    /// on the chip with Undo when it changed anything. Returns whether it was
    /// made.
    pub(super) fn commit_hive_edit(
        &mut self,
        label: &str,
        operations: &[StoreOperation],
        line: String,
    ) -> bool {
        match self.settings.session.commit_operations(operations, None) {
            Ok(mut committed) => {
                let changes = std::mem::take(&mut committed.changes);
                let changed = !changes.is_empty();
                let serial = if changed {
                    self.windows.bar_history.record(Step {
                        label: label.to_owned(),
                        changes,
                    })
                } else {
                    None
                };
                self.hand_to_writer(committed);
                self.hives
                    .bindings
                    .keep_only(self.settings.session.store().hives());
                self.sync_hive_hotkeys();
                self.refresh_window_lists();
                if changed {
                    self.note_hive_line(line, serial.map(LineUndo::BarEdit));
                }
                true
            }
            Err(refused) => {
                eprintln!("hexway: the hive was not changed: {refused}");
                self.note_hive_line(format!("The hive was not changed: {refused}."), None);
                false
            }
        }
    }

    /// Undo the step of the bar's history numbered `serial`, only while it is
    /// still the newest: a step made since is never undone in its place.
    pub(super) fn walk_bar_history(&mut self, serial: u64) {
        let Some(step) = self.windows.bar_history.take_undo_of(serial) else {
            self.note_hive_line("Not undone: the bar was changed since".to_owned(), None);
            return;
        };
        let plan = plan_step(&step, self.settings.session.store(), StepDirection::Undo);
        let label = step.label.clone();
        self.windows.bar_history.undone(step);
        if !plan.operations.is_empty() {
            match self
                .settings
                .session
                .commit_operations(&plan.operations, None)
            {
                Ok(committed) => self.hand_to_writer(committed),
                Err(refused) => eprintln!("hexway: the undo was not made: {refused}"),
            }
        }
        self.hives
            .bindings
            .keep_only(self.settings.session.store().hives());
        self.sync_hive_hotkeys();
        self.refresh_window_lists();
        let line = match plan.skipped {
            0 => format!("Undone: {label}."),
            1 => format!("Undone: {label}. 1 change kept: it was changed in settings.ini since."),
            count => format!(
                "Undone: {label}. {count} changes kept: they were changed in settings.ini since."
            ),
        };
        self.note_hive_line(line, None);
    }
}
