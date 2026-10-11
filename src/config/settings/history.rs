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
use super::step_label::StepLabel;
use crate::config::start::id_part;

// Submodules.
mod by_serial;
mod folding;

use folding::{creates_screen_record, fold_change};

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
pub struct Step<Label = String> {
    pub label: Label,
    pub changes: Vec<Change>,
}

impl<Label: StepLabel> Step<Label> {
    fn text_length(&self) -> usize {
        self.label.text_length() + self.changes.iter().map(Change::text_length).sum::<usize>()
    }
}

/// What folding a change into the newest step did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amended {
    /// The step stands, with this serial.
    Kept(u64),
    /// Every change came back to where it began, so the step went.
    Emptied,
    /// The step grew past the history's bound and went.
    TooLarge,
    /// The step is not the newest any more; nothing changed.
    NotNewest,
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
#[derive(Debug)]
pub struct History<Label = String> {
    undo: Vec<Step<Label>>,
    redo: Vec<Step<Label>>,
    /// The serial of each step in `undo`, in the same order. A step done
    /// again takes a new one.
    serials: Vec<u64>,
    last_serial: u64,
    /// Each step's id, in `undo` and `redo` order: drawn when the step is
    /// recorded and kept through every undo and redo.
    undo_ids: Vec<u64>,
    redo_ids: Vec<u64>,
    last_id: u64,
    /// The id of the step last taken off, which it keeps when it is put
    /// back on the other side.
    taken_id: Option<u64>,
}

impl<Label> Default for History<Label> {
    fn default() -> History<Label> {
        History {
            undo: Vec::new(),
            redo: Vec::new(),
            serials: Vec::new(),
            last_serial: 0,
            undo_ids: Vec::new(),
            redo_ids: Vec::new(),
            last_id: 0,
            taken_id: None,
        }
    }
}

impl<Label: StepLabel> History<Label> {
    pub fn new() -> History<Label> {
        History::default()
    }

    /// Record a new step: it clears what could be redone. A screen record's
    /// creation is never part of a step: another record may name the screen
    /// by then, and undoing the creation would leave that record unusable. Its
    /// removal is, so undoing it brings the screen back. Returns the step's
    /// serial, or `None` when nothing was left to record or the step alone is
    /// over the history's bound: it is refused before anything older goes.
    pub fn record(&mut self, mut step: Step<Label>) -> Option<u64> {
        let had_changes = !step.changes.is_empty();
        step.changes.retain(|change| !creates_screen_record(change));
        if had_changes && step.changes.is_empty() {
            return None;
        }
        self.redo.clear();
        self.redo_ids.clear();
        self.taken_id = None;
        if !Self::fits(&step) {
            return None;
        }
        let serial = self.push_undo(step);
        (self.newest_serial() == Some(serial)).then_some(serial)
    }

    /// Fold `later` into the newest step, numbered `serial`, when it still is
    /// the newest: the step takes `later`'s label, a key it already changed
    /// keeps its first value before and takes the new value after; a key now
    /// back where it began drops out, and a step left with nothing goes.
    /// A step the fold makes too large for the history goes, and nothing
    /// older goes with it.
    pub fn amend_newest(&mut self, serial: u64, later: Step<Label>) -> Amended {
        if self.newest_serial() != Some(serial) {
            return Amended::NotNewest;
        }
        let Some(step) = self.undo.last_mut() else {
            return Amended::NotNewest;
        };
        step.label = later.label;
        for change in later.changes {
            if creates_screen_record(&change) {
                continue;
            }
            fold_change(&mut step.changes, change);
        }
        step.changes.retain(|change| !change.is_unchanged());
        if step.changes.is_empty() {
            self.take_undo();
            return Amended::Emptied;
        }
        if !Self::fits(step) {
            self.take_undo();
            return Amended::TooLarge;
        }
        self.bound();
        Amended::Kept(serial)
    }

    /// Whether `step` alone fits within the history's bound.
    pub fn fits(step: &Step<Label>) -> bool {
        step.text_length() <= MAXIMUM_TEXT_BYTES
    }

    /// The step to undo, taken off the history.
    pub fn take_undo(&mut self) -> Option<Step<Label>> {
        self.serials.pop();
        self.taken_id = self.undo_ids.pop();
        self.undo.pop()
    }

    /// The step with `serial`, taken off the history only while it is the
    /// newest: an undo never takes a step made after it in its place.
    pub fn take_undo_of(&mut self, serial: u64) -> Option<Step<Label>> {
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
    fn push_undo(&mut self, step: Step<Label>) -> u64 {
        self.last_serial += 1;
        let id = self.keep_id();
        self.undo.push(step);
        self.serials.push(self.last_serial);
        self.undo_ids.push(id);
        self.bound();
        self.last_serial
    }

    /// The step to redo, taken off the history.
    pub fn take_redo(&mut self) -> Option<Step<Label>> {
        self.taken_id = self.redo_ids.pop();
        self.redo.pop()
    }

    /// A step just undone, ready to be redone.
    pub fn undone(&mut self, step: Step<Label>) {
        let id = self.keep_id();
        self.redo.push(step);
        self.redo_ids.push(id);
    }

    /// The id of the step last taken off, or a new one.
    fn keep_id(&mut self) -> u64 {
        self.taken_id.take().unwrap_or_else(|| {
            self.last_id += 1;
            self.last_id
        })
    }

    /// A step just redone, ready to be undone again.
    pub fn redone(&mut self, step: Step<Label>) {
        self.push_undo(step);
    }

    /// What an undo would walk back, by its label.
    pub fn undo_label(&self) -> Option<&Label> {
        self.undo.last().map(|step| &step.label)
    }

    /// What a redo would walk forward, by its label.
    pub fn redo_label(&self) -> Option<&Label> {
        self.redo.last().map(|step| &step.label)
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

    /// Every picture a step still names, so none is moved aside while an
    /// undo or a redo could bring its reference back.
    pub fn held_image_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for change in self.undo.iter().chain(&self.redo).flat_map(|step| &step.changes) {
            change.image_names(&mut names);
        }
        names
    }

    /// Drop the oldest steps past the bounds.
    fn bound(&mut self) {
        while self.undo.len() > MAXIMUM_STEPS {
            self.undo.remove(0);
            self.serials.remove(0);
            self.undo_ids.remove(0);
        }
        let held = |steps: &[Step<Label>]| steps.iter().map(Step::text_length).sum::<usize>();
        while held(&self.undo) + held(&self.redo) > MAXIMUM_TEXT_BYTES {
            if !self.undo.is_empty() {
                self.undo.remove(0);
                self.serials.remove(0);
                self.undo_ids.remove(0);
            } else if !self.redo.is_empty() {
                self.redo.remove(0);
                self.redo_ids.remove(0);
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
    use super::{Amended, Change, History, MAXIMUM_TEXT_BYTES, Step};
    use crate::config::settings::operation::RecordLines;

    #[test]
    fn a_picture_a_step_could_bring_back_is_held() {
        let mut history: History = History::new();
        let lines = vec![
            "[tile.1]".to_owned(),
            "icon = image:9f3c0a17e2b4d861.png".to_owned(),
        ];
        let removal = Change::Record {
            section: "tile.1".to_owned(),
            before: Some(RecordLines {
                lines,
                preceding: None,
            }),
            after: None,
        };
        history.record(Step {
            label: "Remove".to_owned(),
            changes: vec![removal],
        });
        assert_eq!(history.held_image_names(), ["9f3c0a17e2b4d861.png"]);
        let undone = history.take_undo().expect("a step");
        history.undone(undone);
        assert_eq!(history.held_image_names(), ["9f3c0a17e2b4d861.png"]);
    }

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

    fn key_change(key: &str, before: Option<&str>, after: Option<&str>) -> Change {
        Change::Key {
            section: "look".to_owned(),
            key: key.to_owned(),
            before: before.map(str::to_owned),
            after: after.map(str::to_owned),
        }
    }

    fn screen_record(before: bool, after: bool) -> Change {
        let lines = || RecordLines {
            lines: vec!["[screen.desk]".to_owned(), "device = x".to_owned()],
            preceding: None,
        };
        Change::Record {
            section: "screen.desk".to_owned(),
            before: before.then(lines),
            after: after.then(lines),
        }
    }

    #[test]
    fn a_screens_removal_is_kept_in_a_step_and_its_creation_is_not() {
        let mut history = History::new();
        let created = Step {
            label: "capture".to_owned(),
            changes: vec![screen_record(false, true)],
        };
        assert_eq!(history.record(created), None);
        let removed = Step {
            label: "forget".to_owned(),
            changes: vec![screen_record(true, false)],
        };
        assert!(history.record(removed).is_some());
        assert_eq!(history.take_undo().map(|step| step.changes.len()), Some(1));
    }

    #[test]
    fn a_step_over_the_bound_on_its_own_is_reported_gone() {
        let mut history = History::new();
        let huge = "x".repeat(MAXIMUM_TEXT_BYTES + 1);
        let step = Step {
            label: "huge".to_owned(),
            changes: vec![key_change("details", None, Some(&huge))],
        };
        assert_eq!(history.record(step), None);
        assert!(!history.can_undo());
    }

    #[test]
    fn amending_keeps_the_first_before_and_drops_a_step_back_where_it_began() {
        let mut history = History::new();
        let first = Step {
            label: "thickness".to_owned(),
            changes: vec![key_change("thickness", Some("48"), Some("40"))],
        };
        let serial = history.record(first).expect("recorded");
        let later = Step {
            label: "thickness again".to_owned(),
            changes: vec![key_change("thickness", Some("40"), Some("32"))],
        };
        assert_eq!(history.amend_newest(serial, later), Amended::Kept(serial));
        let step = history.take_undo().expect("one step");
        assert_eq!(step.label, "thickness again");
        assert_eq!(
            step.changes,
            [key_change("thickness", Some("48"), Some("32"))]
        );
        let serial = history.record(step).expect("recorded again");
        let back = Step {
            label: "thickness back".to_owned(),
            changes: vec![key_change("thickness", Some("32"), Some("48"))],
        };
        assert_eq!(history.amend_newest(serial, back), Amended::Emptied);
        assert!(!history.can_undo());
        assert_eq!(
            history.amend_newest(
                serial,
                Step {
                    label: String::new(),
                    changes: Vec::new(),
                },
            ),
            Amended::NotNewest,
            "only the newest step amends"
        );
    }

    #[test]
    fn an_oversize_step_is_refused_and_leaves_the_older_steps_alone() {
        let mut history = History::new();
        let small = Step {
            label: "small".to_owned(),
            changes: vec![key_change("thickness", Some("48"), Some("40"))],
        };
        let serial = history.record(small).expect("recorded");
        let huge = "x".repeat(MAXIMUM_TEXT_BYTES + 1);
        let step = Step {
            label: "huge".to_owned(),
            changes: vec![key_change("details", None, Some(&huge))],
        };
        assert_eq!(history.record(step), None);
        assert_eq!(history.newest_serial(), Some(serial));
    }

    #[test]
    fn an_amend_that_grows_too_large_drops_only_that_step() {
        let mut history = History::new();
        let older = Step {
            label: "older".to_owned(),
            changes: vec![key_change("width", Some("1"), Some("2"))],
        };
        let older = history.record(older).expect("recorded");
        let newest = Step {
            label: "newest".to_owned(),
            changes: vec![key_change("details", None, Some("a"))],
        };
        let serial = history.record(newest).expect("recorded");
        let huge = "x".repeat(MAXIMUM_TEXT_BYTES + 1);
        let later = Step {
            label: "later".to_owned(),
            changes: vec![key_change("details", Some("a"), Some(&huge))],
        };
        assert_eq!(history.amend_newest(serial, later), Amended::TooLarge);
        assert_eq!(history.newest_serial(), Some(older));
    }

    #[test]
    fn amending_an_older_serial_is_refused() {
        let mut history = History::new();
        let first = Step {
            label: "a".to_owned(),
            changes: vec![key_change("thickness", Some("48"), Some("40"))],
        };
        let older = history.record(first).expect("recorded");
        let second = Step {
            label: "b".to_owned(),
            changes: vec![key_change("width", Some("1"), Some("2"))],
        };
        history.record(second).expect("recorded");
        let later = Step {
            label: "c".to_owned(),
            changes: vec![key_change("thickness", Some("40"), Some("32"))],
        };
        assert_eq!(history.amend_newest(older, later), Amended::NotNewest);
        assert_eq!(
            history.take_undo().map(|step| step.label),
            Some("b".to_owned())
        );
    }

    #[test]
    fn a_screen_record_edited_stays_in_a_step_and_an_amend_drops_its_creation() {
        let mut history = History::new();
        let edited = Step {
            label: "edit".to_owned(),
            changes: vec![screen_record(true, true)],
        };
        history.record(edited).expect("an edit of a screen is kept");
        let first = Step {
            label: "thickness".to_owned(),
            changes: vec![key_change("thickness", Some("48"), Some("40"))],
        };
        let serial = history.record(first).expect("recorded");
        let later = Step {
            label: "again".to_owned(),
            changes: vec![screen_record(false, true)],
        };
        assert_eq!(history.amend_newest(serial, later), Amended::Kept(serial));
        assert_eq!(history.take_undo().map(|step| step.changes.len()), Some(1));
    }
}
