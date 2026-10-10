//! A routine's steps added, moved, duplicated and removed. Whenever steps
//! come, go or move, every step is numbered 1 to n in run order, each `order`
//! written only where it differs: renumbering keeps the routine's
//! fingerprint, a new order changes it. Removing the step `finish_on` names
//! takes `finish_on` along.

// -- Crate Imports --
use super::entries::{EditorRecords, RoutineEntries};
use super::record_edit::{RecordEdit, RecordRefusal};
use super::record_helpers::{insert, remove, remove_key, routine_of};
use crate::config::settings::StoreOperation;
use crate::config::start::record_id::IdDrawer;

/// The operations of an added, moved or removed step, and the step a new
/// one is written as.
pub(super) fn step_operations(
    records: &EditorRecords,
    edit: &RecordEdit,
    ids: &mut IdDrawer<'_>,
) -> Result<(Vec<StoreOperation>, Option<String>), RecordRefusal> {
    match edit {
        RecordEdit::AddStep {
            routine,
            after,
            keys,
        } => {
            let entries = routine_of(records, routine)?;
            let section = format!("routine_step.{}.{}", entries.keys.id, ids.draw());
            let mut order = step_sections(entries);
            let at = match after {
                Some(step) => order
                    .iter()
                    .position(|held| held.eq_ignore_ascii_case(step))
                    .map_or(order.len(), |index| index + 1),
                None => order.len(),
            };
            let previous = match at.checked_sub(1) {
                Some(index) => order[index].clone(),
                None => entries.keys.section.clone(),
            };
            order.insert(at, section.clone());
            let mut lines = vec![format!("[{section}]"), format!("order = {}", at + 1)];
            lines.extend(keys.iter().map(|(key, value)| format!("{key} = {value}")));
            let mut operations = vec![insert(section.clone(), lines, Some(previous))];
            operations.extend(renumber(entries, &order, Some(&section)));
            Ok((operations, Some(section)))
        }
        RecordEdit::MoveStep {
            routine,
            step,
            down,
        } => {
            let entries = routine_of(records, routine)?;
            let mut order = step_sections(entries);
            let index = place_of(&order, step)?;
            let other = if *down {
                index + 1
            } else {
                index.checked_sub(1).ok_or(RecordRefusal::NothingChanged)?
            };
            if other >= order.len() {
                return Err(RecordRefusal::NothingChanged);
            }
            order.swap(index, other);
            Ok((renumber(entries, &order, None), None))
        }
        RecordEdit::RemoveStep { routine, step } => {
            let entries = routine_of(records, routine)?;
            let mut order = step_sections(entries);
            let index = place_of(&order, step)?;
            let section = order.remove(index);
            let mut operations = vec![remove(&section)];
            let step_id = section.rsplit('.').next().unwrap_or_default();
            let finish_on = entries.keys.value("finish_on");
            if finish_on.is_some_and(|finish_on| finish_on.eq_ignore_ascii_case(step_id)) {
                operations.push(remove_key(&entries.keys.section, "finish_on"));
            }
            operations.extend(renumber(entries, &order, None));
            Ok((operations, None))
        }
        _ => Err(RecordRefusal::NotAllowed),
    }
}

/// The step that duplicates `step`: its keys but `order`, right after it.
pub(super) fn duplicate_of(
    records: &EditorRecords,
    routine: &str,
    step: &str,
) -> Result<RecordEdit, RecordRefusal> {
    let entries = routine_of(records, routine)?;
    let original = entries
        .steps
        .iter()
        .find(|entry| entry.readable && entry.keys.section.eq_ignore_ascii_case(step))
        .ok_or(RecordRefusal::Missing)?;
    let keys = original
        .keys
        .keys
        .iter()
        .filter(|(key, _)| key != "order")
        .cloned()
        .collect();
    Ok(RecordEdit::AddStep {
        routine: entries.keys.section.clone(),
        after: Some(original.keys.section.clone()),
        keys,
    })
}

/// The routine's steps by section, in run order.
fn step_sections(entries: &RoutineEntries) -> Vec<String> {
    entries
        .steps
        .iter()
        .map(|step| step.keys.section.clone())
        .collect()
}

fn place_of(order: &[String], step: &str) -> Result<usize, RecordRefusal> {
    order
        .iter()
        .position(|held| held.eq_ignore_ascii_case(step))
        .ok_or(RecordRefusal::Missing)
}

/// The `order` keys that number `order` 1 to n, each written only where it
/// differs; `inserted` already carries its own, and a step whose lines
/// cannot be read is left as it is.
fn renumber(
    entries: &RoutineEntries,
    order: &[String],
    inserted: Option<&String>,
) -> Vec<StoreOperation> {
    order
        .iter()
        .enumerate()
        .filter(|(_, section)| Some(*section) != inserted)
        .filter_map(|(index, section)| {
            let step = entries
                .steps
                .iter()
                .find(|step| step.readable && step.keys.section == *section)?;
            let wanted = (index + 1).to_string();
            (step.keys.value("order") != Some(wanted.as_str())).then(|| StoreOperation::SetKey {
                section: section.clone(),
                key: "order".to_owned(),
                value: wanted,
            })
        })
        .collect()
}
