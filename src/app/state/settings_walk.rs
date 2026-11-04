//! Walking a step of the settings history back or forward on `settings.ini`:
//! compare-and-set against the file as it is now, each change weighed first
//! for what it does to Start's reach. A walk the guard refuses puts the step
//! back where it was.

// -- Crate Imports --
use super::AppState;
use super::screens::{GuardMark, Verdict, walk_ends_guard};
use crate::config::{Step, StepDirection, StoreOperation, plan_step};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy::{self as copy, edit_refusal_reason};

impl AppState {
    /// Walk `step`, taken off the history, back (`undo`) or forward. Walking
    /// the change on trial back ends its wait; any other walk is weighed like
    /// a change, and one refused puts the step back where it was.
    pub(super) fn walk_settings_step(&mut self, step: Step<Phrase>, id: u64, undo: bool) {
        self.settings_app.last_step = None;
        if !self.handover_lets_walk(id, undo, &step) {
            if undo {
                self.settings_app.history.redone(step);
            } else {
                self.settings_app.history.undone(step);
            }
            return;
        }
        let direction = if undo {
            StepDirection::Undo
        } else {
            StepDirection::Redo
        };
        let plan = plan_step(&step, self.settings.session.store(), direction);
        let ends_guard = self
            .screens
            .guard_mark()
            .is_some_and(|mark| walk_ends_guard(mark, id, undo));
        let verdict = if ends_guard {
            self.end_guard();
            Verdict::Apply
        } else {
            self.weigh(self.settings.session.store(), &plan.operations)
        };
        let refused = match verdict {
            Verdict::Apply => false,
            Verdict::Guard => !self.start_countdown(),
            Verdict::RefuseNowhere | Verdict::RefuseUntilKept | Verdict::RefuseStatus => true,
        };
        if refused {
            if undo {
                self.settings_app.history.redone(step);
            } else {
                self.settings_app.history.undone(step);
            }
            self.refuse_change(verdict);
            self.refresh_settings_window();
            return;
        }
        let walked = if undo { copy::UNDID } else { copy::REDID };
        let kept = (verdict == Verdict::Guard).then(|| step.clone());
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
        let guarded = verdict == Verdict::Guard;
        if !plan.operations.is_empty() {
            self.screens.guard_pending = guarded;
            let before = self.settings.session.store().start().clone();
            let committed = self
                .settings
                .session
                .commit_operations(&plan.operations, None);
            match committed {
                Ok(committed) => {
                    self.hand_to_writer(committed);
                    self.carry_trust(&before);
                }
                Err(refused) => {
                    let reason = edit_refusal_reason(&refused);
                    line = Phrase::new(copy::NOT_WALKED_BACK).with_phrase("reason", reason);
                }
            }
            self.screens.guard_pending = false;
        }
        if let Some(step) = kept {
            self.start_guard(GuardMark { id, forward: !undo }, step, None);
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
}

/// `first`, then the sentence `next` after it.
pub(super) fn then(first: Phrase, next: Phrase) -> Phrase {
    Phrase::new(copy::THEN)
        .with_phrase("first", first)
        .with_phrase("next", next)
}
