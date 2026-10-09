//! Undo and redo. A step is the list of changes one commit made, with the raw
//! text before and after each. Walking a step back (or forward again) is
//! compare-and-set, change by change against the file as it is now: a key is
//! set back only while it still holds the value the step gave it, an inserted
//! record is removed only while its entries are still the step's, and a
//! removed record comes back only while nothing has its name. A change made
//! since by hand, or by another history, is skipped and counted, never
//! clobbered. The history is bounded by step count and by the text it holds,
//! oldest steps first, and lives in memory only.

// -- Crate Imports --
use super::operation::{Change, StoreOperation};
use crate::config::records::{RecordClass, record_class_of};
use crate::config::start::id_part;

/// The most steps a history keeps.
const MAXIMUM_STEPS: usize = 50;
/// The most text a history holds, in bytes: a reset of a large layout is
/// large.
const MAXIMUM_TEXT_BYTES: usize = 4 * 1024 * 1024;

// ########
// # Step #
// ########

/// What one commit changed, and what to call it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub label: String,
    pub changes: Vec<Change>,
}

impl Step {
    fn text_length(&self) -> usize {
        self.label.len() + self.changes.iter().map(Change::text_length).sum::<usize>()
    }
}

/// Which way a step is walked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepDirection {
    Undo,
    Redo,
}

/// The operations a walk makes, and how many changes it skipped.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct StepPlan {
    pub operations: Vec<StoreOperation>,
    pub skipped: usize,
}

// ###########
// # History #
// ###########

/// One history of steps: what can be undone, newest last, and what can be
/// redone.
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The serial of each step in `undo`, in the same order. A step done
    /// again takes a new one.
    serials: Vec<u64>,
    last_serial: u64,
}

impl History {
    pub fn new() -> History {
        History::default()
    }

    /// Record a new step: it clears what could be redone. A screen record is
    /// never part of a step: another arrangement may name it by then, and
    /// undoing its creation would leave that arrangement unusable. Returns
    /// the step's serial, or `None` when nothing was left to record.
    pub fn record(&mut self, mut step: Step) -> Option<u64> {
        let had_changes = !step.changes.is_empty();
        step.changes
            .retain(|change| record_class_of(change.section()) != Some(RecordClass::Screen));
        if had_changes && step.changes.is_empty() {
            return None;
        }
        self.redo.clear();
        Some(self.push_undo(step))
    }

    /// The step to undo, taken off the history.
    pub fn take_undo(&mut self) -> Option<Step> {
        self.serials.pop();
        self.undo.pop()
    }

    /// The step with `serial`, taken off the history only while it is the
    /// newest: an undo never takes a step made after it in its place.
    pub fn take_undo_of(&mut self, serial: u64) -> Option<Step> {
        if self.newest_serial() != Some(serial) {
            return None;
        }
        self.take_undo()
    }

    /// The serial of the step an undo would take now.
    pub fn newest_serial(&self) -> Option<u64> {
        self.serials.last().copied()
    }

    /// Put `step` on top of what can be undone, under a new serial.
    fn push_undo(&mut self, step: Step) -> u64 {
        self.last_serial += 1;
        self.undo.push(step);
        self.serials.push(self.last_serial);
        self.bound();
        self.last_serial
    }

    /// The step to redo, taken off the history.
    pub fn take_redo(&mut self) -> Option<Step> {
        self.redo.pop()
    }

    /// A step just undone, ready to be redone.
    pub fn undone(&mut self, step: Step) {
        self.redo.push(step);
    }

    /// A step just redone, ready to be undone again.
    pub fn redone(&mut self, step: Step) {
        self.push_undo(step);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Every record id a step still holds, so no new record takes one.
    pub fn held_ids(&self) -> Vec<String> {
        self.undo
            .iter()
            .chain(&self.redo)
            .flat_map(|step| &step.changes)
            .filter_map(|change| id_part(change.section()))
            .collect()
    }

    /// Drop the oldest steps past the bounds.
    fn bound(&mut self) {
        while self.undo.len() > MAXIMUM_STEPS {
            self.undo.remove(0);
            self.serials.remove(0);
        }
        let held = |steps: &[Step]| steps.iter().map(Step::text_length).sum::<usize>();
        while held(&self.undo) + held(&self.redo) > MAXIMUM_TEXT_BYTES {
            if !self.undo.is_empty() {
                self.undo.remove(0);
                self.serials.remove(0);
            } else if !self.redo.is_empty() {
                self.redo.remove(0);
            } else {
                break;
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{History, Step};

    fn step(label: &str) -> Step {
        Step {
            label: label.to_owned(),
            changes: Vec::new(),
        }
    }

    #[test]
    fn each_step_has_its_own_serial_and_a_step_done_again_takes_a_new_one() {
        let mut history = History::new();
        let first = history.record(step("first"));
        let second = history.record(step("second"));
        assert_ne!(first, second);
        assert_eq!(history.newest_serial(), second);
        let undone = history.take_undo().expect("the second step");
        assert_eq!(history.newest_serial(), first);
        history.undone(undone);
        let redone = history.take_redo().expect("the second step again");
        history.redone(redone);
        assert!(
            history
                .newest_serial()
                .is_some_and(|serial| Some(serial) != second),
            "a line about the step before its undo no longer names it"
        );
    }

    #[test]
    fn a_step_is_undone_by_its_serial_only_while_it_is_the_newest() {
        let mut history = History::new();
        let first = history.record(step("first")).expect("recorded");
        let second = history.record(step("second")).expect("recorded");
        assert!(
            history.take_undo_of(first).is_none(),
            "a step made since stands in the way"
        );
        assert_eq!(history.newest_serial(), Some(second), "nothing was taken");
        assert_eq!(
            history.take_undo_of(second).map(|step| step.label),
            Some("second".to_owned())
        );
        assert_eq!(
            history.take_undo_of(first).map(|step| step.label),
            Some("first".to_owned())
        );
    }
}
