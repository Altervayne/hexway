//! A step found by its id on either side of the history, or its id by its
//! serial: a step on trial is walked back alone, even when changes were made
//! after it, and is known again after an undo and a redo. What could be
//! redone can also be forgotten.

// -- Crate Imports --
use super::super::step_label::StepLabel;
use super::{History, Step};

impl<Label: StepLabel> History<Label> {
    /// How many steps can be undone, and how many redone.
    pub fn counts(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    /// The ids of the steps that can be undone, oldest first, and of those
    /// that can be redone.
    pub fn ids(&self) -> (&[u64], &[u64]) {
        (&self.undo_ids, &self.redo_ids)
    }

    /// Forget every step that could be redone: steps taken back to be
    /// dropped, not walked forward again.
    pub fn forget_redo(&mut self) {
        self.redo.clear();
        self.redo_ids.clear();
    }

    /// The id of the step numbered `serial`, while it can still be undone.
    pub fn id_of(&self, serial: u64) -> Option<u64> {
        let index = self.serials.iter().position(|held| *held == serial)?;
        self.undo_ids.get(index).copied()
    }

    /// The id of the step an undo would take now.
    pub fn newest_undo_id(&self) -> Option<u64> {
        self.undo_ids.last().copied()
    }

    /// The id of the step a redo would take now.
    pub fn newest_redo_id(&self) -> Option<u64> {
        self.redo_ids.last().copied()
    }

    /// The step with id `id`, and whether it can be undone (else redone).
    pub fn step_with_id(&self, id: u64) -> Option<(&Step<Label>, bool)> {
        if let Some(index) = self.undo_ids.iter().position(|held| *held == id) {
            return self.undo.get(index).map(|step| (step, true));
        }
        let index = self.redo_ids.iter().position(|held| *held == id)?;
        self.redo.get(index).map(|step| (step, false))
    }

    /// Take the step with id `id` off the history, from either side,
    /// wherever it sits. The steps after it stay, each walked on its own.
    pub fn take_with_id(&mut self, id: u64) -> Option<Step<Label>> {
        if let Some(index) = self.undo_ids.iter().position(|held| *held == id) {
            self.undo_ids.remove(index);
            self.serials.remove(index);
            return Some(self.undo.remove(index));
        }
        let index = self.redo_ids.iter().position(|held| *held == id)?;
        self.redo_ids.remove(index);
        Some(self.redo.remove(index))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::{History, Step};

    fn step(label: &str) -> Step {
        Step {
            label: label.to_owned(),
            changes: Vec::new(),
        }
    }

    fn label(step: Option<&Step>) -> Option<&str> {
        step.map(|step| step.label.as_str())
    }

    #[test]
    fn a_step_keeps_its_id_through_undo_and_redo_but_takes_a_new_serial() {
        let mut history = History::new();
        history.record(step("first"));
        let serial = history.record(step("second")).expect("recorded");
        let id = history.id_of(serial).expect("an id");
        assert_eq!(history.newest_undo_id(), Some(id));
        let taken = history.take_undo().expect("the second step");
        history.undone(taken);
        assert_eq!(history.newest_redo_id(), Some(id));
        let found = history
            .step_with_id(id)
            .map(|(step, undoable)| (step.label.as_str(), undoable));
        assert_eq!(found, Some(("second", false)));
        let taken = history.take_redo().expect("the second step again");
        history.redone(taken);
        let again = history.newest_serial().expect("a serial");
        assert_ne!(again, serial);
        assert_eq!(history.id_of(again), Some(id));
        assert!(
            history
                .step_with_id(id)
                .is_some_and(|(_, undoable)| undoable)
        );
    }

    #[test]
    fn a_step_is_found_and_taken_by_its_id_wherever_it_sits() {
        let mut history = History::new();
        let first = history.record(step("first")).expect("recorded");
        let second = history.record(step("second")).expect("recorded");
        let third = history.record(step("third")).expect("recorded");
        let id = history.id_of(second).expect("an id");
        let first_id = history.id_of(first).expect("an id");
        assert_eq!(
            label(history.step_with_id(id).map(|(step, _)| step)),
            Some("second")
        );
        assert_eq!(
            label(history.step_with_id(first_id).map(|(step, _)| step)),
            Some("first")
        );
        assert_eq!(label(history.take_with_id(id).as_ref()), Some("second"));
        assert!(history.step_with_id(id).is_none());
        assert_eq!(history.newest_serial(), Some(third));
        let third_id = history.id_of(third).expect("an id");
        assert_eq!(
            label(history.take_with_id(third_id).as_ref()),
            Some("third")
        );
        assert_eq!(history.newest_serial(), Some(first));
        assert!(history.take_with_id(999).is_none());
    }

    #[test]
    fn a_step_undone_is_taken_by_its_id_from_the_redo_side() {
        let mut history = History::new();
        let first = history.record(step("first")).expect("recorded");
        let second = history.record(step("second")).expect("recorded");
        let first_id = history.id_of(first).expect("an id");
        let second_id = history.id_of(second).expect("an id");
        for _ in 0..2 {
            let taken = history.take_undo().expect("a step");
            history.undone(taken);
        }
        assert_eq!(history.newest_redo_id(), Some(first_id));
        assert_eq!(label(history.take_with_id(second_id).as_ref()), Some("second"));
        assert_eq!(history.newest_redo_id(), Some(first_id), "the other stays");
        let redone = history.take_redo().expect("the first step");
        assert_eq!(redone.label, "first");
        assert!(history.take_redo().is_none(), "the second was taken");
    }
}
