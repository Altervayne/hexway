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
use super::line_editor::LineEditor;
use super::operation::{Change, RecordLines, StoreOperation};
use super::store::SettingsStore;
use crate::config::start::{id_part, is_start_record_name};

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
}

impl History {
    pub fn new() -> History {
        History::default()
    }

    /// Record a new step: it clears what could be redone.
    pub fn record(&mut self, step: Step) {
        self.redo.clear();
        self.undo.push(step);
        self.bound();
    }

    /// The step to undo, taken off the history.
    pub fn take_undo(&mut self) -> Option<Step> {
        self.undo.pop()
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
        self.undo.push(step);
        self.bound();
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
        }
        let held = |steps: &[Step]| steps.iter().map(Step::text_length).sum::<usize>();
        while held(&self.undo) + held(&self.redo) > MAXIMUM_TEXT_BYTES {
            if !self.undo.is_empty() {
                self.undo.remove(0);
            } else if !self.redo.is_empty() {
                self.redo.remove(0);
            } else {
                break;
            }
        }
    }
}

// ############
// # Planning #
// ############

/// The operations that walk `step` the way `direction` says on `store`, each
/// checked against the file as the operations before it leave it.
pub fn plan_step(step: &Step, store: &SettingsStore, direction: StepDirection) -> StepPlan {
    let mut plan = StepPlan::default();
    let mut editor = store.editor();
    let changes: Vec<&Change> = match direction {
        StepDirection::Undo => step.changes.iter().rev().collect(),
        StepDirection::Redo => step.changes.iter().collect(),
    };
    let restorable = restorable_records(&changes, &editor, direction);
    for change in changes {
        let Some(operation) = operation_for(change, &editor, direction, &restorable) else {
            plan.skipped += 1;
            continue;
        };
        match editor.apply(&operation) {
            Ok(_) => plan.operations.push(operation),
            Err(_) => plan.skipped += 1,
        }
    }
    plan
}

/// The records a walk brings back, how each reads, and the parent it names.
fn returning<'a>(
    changes: &[&'a Change],
    direction: StepDirection,
) -> Vec<(&'a str, Option<String>)> {
    changes
        .iter()
        .filter_map(|change| match (change, direction) {
            (
                Change::Record {
                    section,
                    before: Some(lines),
                    after: None,
                },
                StepDirection::Undo,
            )
            | (
                Change::Record {
                    section,
                    before: None,
                    after: Some(lines),
                },
                StepDirection::Redo,
            ) => {
                let entries = lines.entries();
                let parent = entries.into_iter().find(|(key, _)| key == "parent");
                Some((section.as_str(), parent.map(|(_, parent)| parent)))
            }
            _ => None,
        })
        .collect()
}

/// The records a walk may bring back: those whose parent the file holds, or
/// that the walk brings back too. A record whose parent is gone would be an
/// orphan that hides the default layout, so it is skipped.
fn restorable_records(
    changes: &[&Change],
    store: &LineEditor,
    direction: StepDirection,
) -> Vec<String> {
    let mut kept: Vec<(&str, Option<String>)> = returning(changes, direction);
    loop {
        let count = kept.len();
        let names: Vec<String> = kept
            .iter()
            .map(|(name, _)| name.to_ascii_lowercase())
            .collect();
        kept.retain(|(_, parent)| {
            parent.as_ref().is_none_or(|parent| {
                store.holds(parent) || names.contains(&parent.to_ascii_lowercase())
            })
        });
        if kept.len() == count {
            return names;
        }
    }
}

/// The operation that walks one change, or `None` when the file no longer
/// holds what the change left there, or a record it brings back has lost its
/// parent.
fn operation_for(
    change: &Change,
    store: &LineEditor,
    direction: StepDirection,
    restorable: &[String],
) -> Option<StoreOperation> {
    match change {
        Change::Key {
            section,
            key,
            before,
            after,
        } => {
            let (expected, wanted) = match direction {
                StepDirection::Undo => (after, before),
                StepDirection::Redo => (before, after),
            };
            if is_start_record_name(section) && !store.holds(section) {
                return None;
            }
            if store.value_of(section, key) != *expected {
                return None;
            }
            Some(match wanted {
                Some(value) => StoreOperation::SetKey {
                    section: section.clone(),
                    key: key.clone(),
                    value: value.clone(),
                },
                None => StoreOperation::RemoveKey {
                    section: section.clone(),
                    key: key.clone(),
                },
            })
        }
        Change::Record {
            section,
            before,
            after,
        } => {
            let (present, absent) = match direction {
                StepDirection::Undo => (after, before),
                StepDirection::Redo => (before, after),
            };
            match (present, absent) {
                // The walk removes a record the change put there.
                (Some(lines), None) => {
                    let unchanged = store.entries_of(section) == Some(lines.entries());
                    unchanged.then(|| StoreOperation::RemoveRecord {
                        section: section.clone(),
                    })
                }
                // The walk brings back a record the change removed.
                (None, Some(RecordLines { lines, preceding })) => {
                    let has_parent = restorable.contains(&section.to_ascii_lowercase());
                    (!store.holds(section) && has_parent).then(|| StoreOperation::InsertRecord {
                        section: section.clone(),
                        lines: lines.clone(),
                        after: preceding.clone(),
                    })
                }
                _ => None,
            }
        }
    }
}
