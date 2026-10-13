//! The bar's own history: pin and hive edits, apart from Start's. A hive edit
//! commits as one step and says so on the chip, whose Undo walks back exactly
//! that step, only while it is still the newest, against the file as it is
//! now; a change made since by hand or from elsewhere is kept, and said. An
//! edit that changed nothing says nothing and offers no Undo. Screen records
//! a capture made stay out of every step.

// -- Crate Imports --
use super::AppState;
use super::hive_state::LineUndo;
use super::hive_words::{NOT_CHANGED, NOT_UNDONE, UNDONE, UNDONE_KEPT};
use crate::config::{Step, StepDirection, StoreOperation, plan_step};
use crate::locale::TextKey;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy::edit_refusal_reason;

impl AppState {
    /// Commit a hive edit as one step of the bar's history, and say `line`
    /// on the chip with Undo when it changed anything. Returns whether it was
    /// made.
    pub(super) fn commit_hive_edit(
        &mut self,
        label: TextKey,
        operations: &[StoreOperation],
        line: Phrase,
    ) -> bool {
        if !self.leaves_start_alone(operations) {
            return false;
        }
        match self.settings.session.commit_operations(operations, None) {
            Ok(mut committed) => {
                let changes = std::mem::take(&mut committed.changes);
                let changed = !changes.is_empty();
                let serial = if changed {
                    self.windows.bar_history.record(Step {
                        label: Phrase::new(label),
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
                let reason = edit_refusal_reason(&refused);
                self.note_hive_line(Phrase::new(NOT_CHANGED).with_phrase("reason", reason), None);
                false
            }
        }
    }

    /// Undo the step of the bar's history numbered `serial`, only while it is
    /// still the newest: a step made since is never undone in its place.
    pub(super) fn walk_bar_history(&mut self, serial: u64) {
        let Some(step) = self.windows.bar_history.take_undo_of(serial) else {
            self.note_hive_line(Phrase::new(NOT_UNDONE), None);
            return;
        };
        let plan = plan_step(&step, self.settings.session.store(), StepDirection::Undo);
        let label = step.label.clone();
        self.windows.bar_history.undone(step);
        if !plan.operations.is_empty() && self.leaves_start_alone(&plan.operations) {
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
        self.refresh_tray();
        let line = match plan.skipped {
            0 => Phrase::new(UNDONE).with_phrase("step", label),
            count => Phrase::counted(UNDONE_KEPT, count).with_phrase("step", label),
        };
        self.note_hive_line(line, None);
    }
}
