//! Changes made in the settings window, as steps of its own history. A change
//! commits as one step and applies live; a change to the same row within a
//! moment joins the step before it, so a burst of clicks is one Undo. Undo
//! and Redo walk the history with compare-and-set: a key changed since by
//! hand, by Start or by the bar is skipped and said, never clobbered. A step
//! the history cannot hold is said too, rather than silently lost.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::settings_window::{LastStep, joins};
use crate::config::{Amended, BackupPin, History, Step, StepDirection, StoreOperation, plan_step};
use crate::ui::StepRow;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy::{self as copy, edit_refusal_reason};

impl AppState {
    /// Commit a change named `label`, apply it, and record it as a step of
    /// the settings history, joining the step before it when the `coalesce`
    /// row changed a moment ago. Any older status line loses its Undo, which
    /// would walk back something else now. Returns the serial of the step the
    /// change is part of, or `None` when it was refused, too large to undo, or
    /// changed nothing.
    pub(super) fn commit_settings_change(
        &mut self,
        label: Phrase,
        operations: Vec<StoreOperation>,
        coalesce: Option<StepRow>,
        pin: Option<BackupPin>,
    ) -> Option<u64> {
        let now = Instant::now();
        if let Some(instance) = self.settings_app.instance.as_mut() {
            if instance.view.drop_status_action() {
                instance.handle.invalidate_all();
            }
        }
        let newest = self.settings_app.history.newest_serial();
        let last = self.settings_app.last_step.as_ref();
        let joined = coalesce.and_then(|row| joins(last, row, now, newest));
        let mut committed = match self.settings.session.commit_operations(&operations, pin) {
            Ok(committed) => committed,
            Err(refused) => {
                let line = Phrase::new(copy::NOT_CHANGED)
                    .with_phrase("reason", edit_refusal_reason(&refused));
                self.announce_in_settings(line, None);
                return None;
            }
        };
        let changes = std::mem::take(&mut committed.changes);
        self.hand_to_writer(committed);
        let mut recorded = None;
        if !changes.is_empty() {
            let history = &mut self.settings_app.history;
            let step = Step {
                label: label.clone(),
                changes,
            };
            let too_large = match joined {
                Some(serial) => match history.amend_newest(serial, step) {
                    Amended::Kept(serial) => {
                        recorded = Some(serial);
                        false
                    }
                    Amended::TooLarge => true,
                    Amended::Emptied | Amended::NotNewest => false,
                },
                None => {
                    let fits = History::fits(&step);
                    recorded = history.record(step);
                    !fits
                }
            };
            self.settings_app.last_step = recorded.zip(coalesce).map(|(serial, row)| LastStep {
                row,
                at: now,
                serial,
            });
            if too_large {
                let line = Phrase::new(copy::TOO_LARGE_TO_UNDO).with_phrase("step", label);
                self.announce_in_settings(line, None);
            }
        }
        self.apply_settings_change();
        self.refresh_settings_window();
        recorded
    }

    /// Undo (`undo`) or redo the newest step of the settings history.
    pub(super) fn walk_settings_history(&mut self, undo: bool) {
        let history = &mut self.settings_app.history;
        let step = if undo {
            history.take_undo()
        } else {
            history.take_redo()
        };
        if let Some(step) = step {
            self.walk_settings_step(step, undo);
        }
    }

    /// The status line's Undo: walk back the step numbered `serial`, only
    /// while it is still the newest, so a change made since is never undone
    /// in its place.
    pub(super) fn undo_settings_step(&mut self, serial: u64) {
        match self.settings_app.history.take_undo_of(serial) {
            Some(step) => self.walk_settings_step(step, true),
            None => self.announce_in_settings(Phrase::new(copy::NOT_UNDONE_CHANGED_SINCE), None),
        }
    }

    /// Walk `step`, taken off the history, back (`undo`) or forward.
    fn walk_settings_step(&mut self, step: Step<Phrase>, undo: bool) {
        self.settings_app.last_step = None;
        let direction = if undo {
            StepDirection::Undo
        } else {
            StepDirection::Redo
        };
        let plan = plan_step(&step, self.settings.session.store(), direction);
        let walked = if undo { copy::UNDID } else { copy::REDID };
        let mut line = Phrase::new(walked).with_phrase("step", step.label.clone());
        if undo {
            self.settings_app.history.undone(step);
        } else {
            self.settings_app.history.redone(step);
        }
        if plan.skipped > 0 {
            line = then(line, Phrase::counted(copy::SKIPPED, plan.skipped));
        }
        let locked = plan
            .operations
            .iter()
            .any(|operation| self.locked_by_config(operation));
        if locked {
            line = then(line, Phrase::new(copy::STILL_SET_BY_CONFIG));
        }
        if !plan.operations.is_empty() {
            match self
                .settings
                .session
                .commit_operations(&plan.operations, None)
            {
                Ok(committed) => self.hand_to_writer(committed),
                Err(refused) => {
                    let reason = edit_refusal_reason(&refused);
                    line = Phrase::new(copy::NOT_WALKED_BACK).with_phrase("reason", reason);
                }
            }
        }
        self.apply_settings_change();
        self.announce_in_settings(line, None);
        self.refresh_settings_window();
    }

    /// Whether `config.ini` sets the key an operation writes.
    fn locked_by_config(&self, operation: &StoreOperation) -> bool {
        let (section, key) = match operation {
            StoreOperation::SetKey { section, key, .. }
            | StoreOperation::RemoveKey { section, key } => (section, key),
            _ => return false,
        };
        self.settings.effective.locks().iter().any(|lock| {
            lock.section.eq_ignore_ascii_case(section) && lock.written_key.eq_ignore_ascii_case(key)
        })
    }

    /// Say `words` on the settings window's status line.
    pub(super) fn announce_in_settings(&mut self, words: Phrase, undo: Option<u64>) {
        if let Some(instance) = self.settings_app.instance.as_mut() {
            instance.view.announce(words, undo, Instant::now());
            instance.handle.invalidate_all();
        }
    }
}

/// `first`, then the sentence `next` after it.
fn then(first: Phrase, next: Phrase) -> Phrase {
    Phrase::new(copy::THEN)
        .with_phrase("first", first)
        .with_phrase("next", next)
}

/// The Undo a commit's status line offers: the step it recorded, when it
/// asks to be announced. A refused change, one too large to undo, or one
/// that changed nothing offers none, so no line says "Done" with an Undo
/// that would walk back something else.
pub(super) fn offered_undo(recorded: Option<u64>, announce: bool) -> Option<u64> {
    recorded.filter(|_| announce)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::offered_undo;

    #[test]
    fn only_a_recorded_announced_step_offers_an_undo() {
        assert_eq!(offered_undo(Some(3), true), Some(3));
        assert_eq!(offered_undo(Some(3), false), None);
        assert_eq!(offered_undo(None, true), None, "refused or changed nothing");
    }
}
