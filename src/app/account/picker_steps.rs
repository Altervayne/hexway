//! The steps the account's picker made, so its Ctrl+Z, Ctrl+Y and Esc walk
//! those steps and nothing else. A pick counts only once Start's history
//! holds a step for it: a pick that changed nothing, or one the settings
//! refused, counts for nothing. Esc takes the picker's steps back off the
//! history, newest first, while each is still the newest, and forgets the
//! redo side only when the picker's own undone picks are what it holds.

// -- Crate Imports --
use crate::config::{History, Step, StepLabel};

/// What the open account picker has done to Start's history.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct PickerSteps {
    /// The serials of the picker's steps that can be undone, oldest first.
    done: Vec<u64>,
    /// How many of its steps Ctrl+Z took back, now on the redo side.
    undone: usize,
}

impl PickerSteps {
    /// A pick was committed; `before` and `after` are the history's newest
    /// serial around the commit.
    pub(in crate::app) fn record(&mut self, before: Option<u64>, after: Option<u64>) {
        if let Some(serial) = after.filter(|serial| Some(*serial) != before) {
            self.done.push(serial);
            // A new step clears the redo side.
            self.undone = 0;
        }
    }

    /// Whether Ctrl+Z may walk the newest step: only when it is the picker's.
    pub(in crate::app) fn may_undo<Label: StepLabel>(&self, history: &History<Label>) -> bool {
        self.done.last().is_some_and(|serial| history.newest_serial() == Some(*serial))
    }

    /// Ctrl+Z took the picker's newest step back.
    pub(in crate::app) fn undid(&mut self) {
        if self.done.pop().is_some() {
            self.undone += 1;
        }
    }

    /// Whether Ctrl+Y may walk forward: only a step the picker undid.
    pub(in crate::app) fn may_redo<Label: StepLabel>(&self, history: &History<Label>) -> bool {
        self.undone > 0 && history.can_redo()
    }

    /// Ctrl+Y put a picker step back, under `serial`.
    pub(in crate::app) fn redid(&mut self, serial: Option<u64>) {
        self.undone = self.undone.saturating_sub(1);
        self.done.extend(serial);
    }

    /// Esc: the picker's steps taken off the history, newest first, to be
    /// walked back and dropped.
    pub(in crate::app) fn take_all<Label: StepLabel>(&mut self, history: &mut History<Label>) -> Vec<Step<Label>> {
        let mut taken = Vec::new();
        while let Some(serial) = self.done.pop() {
            match history.take_undo_of(serial) {
                Some(step) => taken.push(step),
                None => break,
            }
        }
        if self.undone > 0 {
            history.forget_redo();
        }
        *self = PickerSteps::default();
        taken
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::PickerSteps;
    use crate::config::{History, Step};

    fn step(label: &str) -> Step<String> {
        Step {
            label: label.to_owned(),
            changes: Vec::new(),
        }
    }

    /// A history holding an earlier tile edit, and that edit undone and
    /// waiting on the redo side.
    fn earlier() -> History<String> {
        let mut history = History::new();
        history.record(step("tile"));
        history.record(step("earlier redo"));
        let undone = history.take_undo().expect("a step");
        history.undone(undone);
        history
    }

    /// Commit `label` as a pick, or a pick that recorded nothing.
    fn pick(history: &mut History<String>, picker: &mut PickerSteps, label: Option<&str>) {
        let before = history.newest_serial();
        if let Some(label) = label {
            history.record(step(label));
        }
        picker.record(before, history.newest_serial());
    }

    #[test]
    fn a_pick_that_changed_nothing_then_esc_keeps_the_earlier_edit_and_its_redo() {
        let mut history = earlier();
        let mut picker = PickerSteps::default();
        // Reset on the Windows picture, re-clicking the glyph set, a refused commit.
        for _ in 0..3 {
            pick(&mut history, &mut picker, None);
        }
        assert!(!picker.may_undo(&history), "Ctrl+Z never reaches the earlier step");
        assert!(picker.take_all(&mut history).is_empty());
        assert_eq!(history.undo_label().map(String::as_str), Some("tile"));
        assert_eq!(history.redo_label().map(String::as_str), Some("earlier redo"));
    }

    #[test]
    fn esc_takes_back_only_the_pickers_own_steps() {
        let mut history = earlier();
        let mut picker = PickerSteps::default();
        pick(&mut history, &mut picker, Some("glyph"));
        pick(&mut history, &mut picker, None);
        pick(&mut history, &mut picker, Some("letters"));
        let taken: Vec<String> = picker.take_all(&mut history).into_iter().map(|step| step.label).collect();
        assert_eq!(taken, ["letters", "glyph"]);
        assert_eq!(history.undo_label().map(String::as_str), Some("tile"));
    }

    #[test]
    fn ctrl_z_and_ctrl_y_walk_the_pickers_steps_alone() {
        let mut history = earlier();
        let mut picker = PickerSteps::default();
        assert!(!picker.may_undo(&history) && !picker.may_redo(&history));
        pick(&mut history, &mut picker, Some("glyph"));
        assert!(picker.may_undo(&history));
        let step = history.take_undo().expect("the pick");
        history.undone(step);
        picker.undid();
        assert!(!picker.may_undo(&history), "the earlier edit is not the picker's");
        assert!(picker.may_redo(&history));
        let step = history.take_redo().expect("the pick");
        history.redone(step);
        picker.redid(history.newest_serial());
        assert!(picker.may_undo(&history));
        let step = history.take_undo().expect("the pick");
        history.undone(step);
        picker.undid();
        assert!(picker.take_all(&mut history).is_empty());
        assert!(!history.can_redo(), "the picker's own undone pick goes");
        assert_eq!(history.undo_label().map(String::as_str), Some("tile"));
    }
}
