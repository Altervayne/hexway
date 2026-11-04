//! Walking a step: the operations that undo or redo it against the file as it
//! is now, each checked before it applies. A record comes back only while its
//! parent (named by a `parent` key or by its header) is there or comes back in
//! the same walk, and a record the walk would remove stays while a child of it
//! stays because the child changed since.

// -- Crate Imports --
use super::history::{Step, StepDirection, StepPlan};
use super::line_editor::LineEditor;
use super::operation::{Change, RecordLines, StoreOperation};
use super::store::SettingsStore;
use crate::config::records::{header_parent, is_record_name};

// ############
// # Planning #
// ############

/// The operations that walk `step` the way `direction` says on `store`, each
/// checked against the file as the operations before it leave it.
pub fn plan_step<Label>(
    step: &Step<Label>,
    store: &SettingsStore,
    direction: StepDirection,
) -> StepPlan {
    plan_step_on(step, store.editor(), direction)
}

/// The same over the lines of any store `editor` was made from.
pub(in crate::config) fn plan_step_on<Label>(
    step: &Step<Label>,
    mut editor: LineEditor,
    direction: StepDirection,
) -> StepPlan {
    let mut plan = StepPlan::default();
    let changes: Vec<&Change> = match direction {
        StepDirection::Undo => step.changes.iter().rev().collect(),
        StepDirection::Redo => step.changes.iter().collect(),
    };
    let restorable = restorable_records(&changes, &editor, direction);
    let held = held_parents(&changes, &editor, direction);
    for change in changes {
        let Some(operation) = operation_for(change, &editor, direction, &restorable, &held) else {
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

/// The parent a record names: its `parent` key, else the parent its header
/// names.
fn parent_of(section: &str, entries: &[(String, String)]) -> Option<String> {
    entries
        .iter()
        .find(|(key, _)| key == "parent")
        .map(|(_, parent)| parent.clone())
        .or_else(|| header_parent(section))
}

/// Whether the walk `direction` removes the record a change put there, and the
/// lines it put there.
fn removed_lines(change: &Change, direction: StepDirection) -> Option<(&str, &RecordLines)> {
    match (change, direction) {
        (
            Change::Record {
                section,
                before: None,
                after: Some(lines),
            },
            StepDirection::Undo,
        )
        | (
            Change::Record {
                section,
                before: Some(lines),
                after: None,
            },
            StepDirection::Redo,
        ) => Some((section.as_str(), lines)),
        _ => None,
    }
}

/// The records a walk brings back, and the parent each names.
fn returning<'a>(
    changes: &[&'a Change],
    direction: StepDirection,
) -> Vec<(&'a str, Option<String>)> {
    let opposite = match direction {
        StepDirection::Undo => StepDirection::Redo,
        StepDirection::Redo => StepDirection::Undo,
    };
    changes
        .iter()
        .filter_map(|change| removed_lines(change, opposite))
        .map(|(section, lines)| (section, parent_of(section, &lines.entries())))
        .collect()
}

/// The records a walk may bring back: those whose parent the file holds, or
/// that the walk brings back too. A record whose parent is gone would be an
/// orphan, so it is skipped.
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

/// The parents a walk must keep: each record it would remove but cannot,
/// because the record changed since, keeps its parent, and a kept parent the
/// walk would remove keeps its own, all the way up, so no record is ever left
/// an orphan.
fn held_parents(changes: &[&Change], store: &LineEditor, direction: StepDirection) -> Vec<String> {
    let removed: Vec<(&str, &RecordLines)> = changes
        .iter()
        .filter_map(|change| removed_lines(change, direction))
        .collect();
    let mut held: Vec<String> = Vec::new();
    loop {
        let count = held.len();
        for (section, lines) in &removed {
            let Some(current) = store.entries_of(section) else {
                continue;
            };
            let kept = current != lines.entries() || held.contains(&section.to_ascii_lowercase());
            let parent = kept
                .then(|| parent_of(section, &current))
                .flatten()
                .map(|parent| parent.to_ascii_lowercase());
            if let Some(parent) = parent.filter(|parent| !held.contains(parent)) {
                held.push(parent);
            }
        }
        if held.len() == count {
            return held;
        }
    }
}

/// The operation that walks one change, or `None` when the file no longer
/// holds what the change left there, a record it brings back has lost its
/// parent, or a record it removes is the parent of one that stays.
fn operation_for(
    change: &Change,
    store: &LineEditor,
    direction: StepDirection,
    restorable: &[String],
    held: &[String],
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
            if is_record_name(section) && !store.holds(section) {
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
                    let parent_of_kept = held.contains(&section.to_ascii_lowercase());
                    (unchanged && !parent_of_kept).then(|| StoreOperation::RemoveRecord {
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
