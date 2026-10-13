//! Changes made in the settings window, as steps of its own history. A change
//! commits as one step and applies live; a change to the same row within a
//! moment joins the step before it, so a burst of clicks is one Undo. Undo
//! and Redo walk the history with compare-and-set: a key changed since by
//! hand, by Start or by the bar is skipped and said, never clobbered. A step
//! the history cannot hold is said too, rather than silently lost. Every
//! change and every walk is weighed for what it does to Start's reach first
//! (see `screens::guard`).

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::screens::{GuardMark, Verdict, walk_ends_guard};
use super::settings_window::{LastStep, joins};
use crate::config::{
    Amended, Applied, BackupPin, History, Step, StepDirection, StoreOperation, plan_step,
};
use crate::ui::StepRow;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy::{self as copy, edit_refusal_reason};

impl AppState {
    /// Commit a change named `label`, weighed first for what it does to
    /// Start's reach (see `screens::guard`). Returns the serial of the step
    /// the change is part of, or `None` when it was refused, too large to
    /// undo, or changed nothing.
    pub(super) fn commit_settings_change(
        &mut self,
        label: Phrase,
        operations: Vec<StoreOperation>,
        coalesce: Option<StepRow>,
        pin: Option<BackupPin>,
    ) -> Option<u64> {
        self.commit_checked(label, operations, coalesce, pin, None)
    }

    /// Commit a change named `label`, apply it, and record it as a step of
    /// the settings history, joining the step before it when the `coalesce`
    /// row changed a moment ago. Any older status line loses its Undo, which
    /// would walk back something else now. Returns as `commit_settings_change`.
    pub(super) fn commit_step(
        &mut self,
        label: Phrase,
        operations: Vec<StoreOperation>,
        coalesce: Option<StepRow>,
        (pin, applied): (Option<BackupPin>, Option<Applied>),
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
        let before = self.settings.session.store().start().clone();
        let session = &mut self.settings.session;
        let mut committed = match session.commit_applied(&operations, applied, pin) {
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
        self.carry_trust(&before);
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
        let (id, step) = if undo {
            (history.newest_undo_id(), history.take_undo())
        } else {
            (history.newest_redo_id(), history.take_redo())
        };
        if let (Some(id), Some(step)) = (id, step) {
            self.walk_settings_step(step, id, undo);
        }
    }

    /// The status line's Undo: walk back the step numbered `serial`, only
    /// while it is still the newest, so a change made since is never undone
    /// in its place.
    pub(super) fn undo_settings_step(&mut self, serial: u64) {
        let id = self.settings_app.history.id_of(serial);
        match (id, self.settings_app.history.take_undo_of(serial)) {
            (Some(id), Some(step)) => self.walk_settings_step(step, id, true),
            _ => self.announce_in_settings(Phrase::new(copy::NOT_UNDONE_CHANGED_SINCE), None),
        }
    }

    /// Walk `step`, taken off the history, back (`undo`) or forward. Walking
    /// the change on trial back ends its wait; any other walk is weighed like
    /// a change, and one refused puts the step back where it was.
    fn walk_settings_step(&mut self, step: Step<Phrase>, id: u64, undo: bool) {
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
