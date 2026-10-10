//! What the editors' changes share: finding a record by section, setting or
//! removing only the keys that change, and the operations themselves.

// -- Crate Imports --
use super::entries::{EditorRecords, RecordKeys, RoutineEntries};
use super::record_edit::RecordRefusal;
use crate::config::settings::StoreOperation;

/// The command, routine or readable step written as `section`.
pub(super) fn find<'a>(records: &'a EditorRecords, section: &str) -> Option<&'a RecordKeys> {
    records
        .commands
        .iter()
        .chain(records.routines.iter().map(|routine| &routine.keys))
        .chain(
            records
                .routines
                .iter()
                .flat_map(|routine| routine.steps.iter())
                .filter(|step| step.readable)
                .map(|step| &step.keys),
        )
        .find(|keys| keys.section.eq_ignore_ascii_case(section))
}

/// The routine written as `section`.
pub(super) fn routine_of<'a>(
    records: &'a EditorRecords,
    section: &str,
) -> Result<&'a RoutineEntries, RecordRefusal> {
    records
        .routines
        .iter()
        .find(|routine| routine.keys.section.eq_ignore_ascii_case(section))
        .ok_or(RecordRefusal::Missing)
}

/// Set or remove `keys` of `written`, each only where it changes.
pub(super) fn set_keys(
    written: &RecordKeys,
    keys: &[(String, Option<String>)],
) -> Vec<StoreOperation> {
    keys.iter()
        .filter_map(|(key, value)| match value {
            Some(value) if written.value(key) != Some(value.as_str()) => {
                Some(StoreOperation::SetKey {
                    section: written.section.clone(),
                    key: key.clone(),
                    value: value.clone(),
                })
            }
            None if written.keys.iter().any(|(held, _)| held == key) => {
                Some(remove_key(&written.section, key))
            }
            _ => None,
        })
        .collect()
}

pub(super) fn insert(section: String, lines: Vec<String>, after: Option<String>) -> StoreOperation {
    StoreOperation::InsertRecord {
        section,
        lines,
        after,
    }
}

pub(super) fn remove(section: &str) -> StoreOperation {
    StoreOperation::RemoveRecord {
        section: section.to_owned(),
    }
}

pub(super) fn remove_key(section: &str, key: &str) -> StoreOperation {
    StoreOperation::RemoveKey {
        section: section.to_owned(),
        key: key.to_owned(),
    }
}
