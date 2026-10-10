//! Deleting a routine or a quick command, and turning a command into a
//! routine. A deletion takes along what points at it: a routine's steps of
//! any health, the tiles that run it, its Quickbar entry, a hive's rebuild. A
//! command a routine still runs is not deleted. "Make it a routine" writes a
//! routine of one step holding the command's own keys, "Ask first" among
//! them, its name, icon and import mark on the routine, points the
//! command's tiles and Quickbar entry at it, and removes the command.

// -- Crate Imports --
use super::entries::EditorRecords;
use super::record_edit::{RecordEdit, RecordRefusal};
use super::record_helpers::{find, insert, remove, remove_key, routine_of};
use crate::config::look::BandEntry;
use crate::config::settings::{Edit, SettingsStore, StoreOperation};
use crate::config::start::icon::ICON_KEYS;
use crate::config::start::record_id::IdDrawer;
use crate::config::start::target::TileTarget;

/// The operations of a deletion or of "Make it a routine", and the routine
/// the latter makes.
pub(super) fn removal_operations(
    store: &SettingsStore,
    records: &EditorRecords,
    edit: &RecordEdit,
    ids: &mut IdDrawer<'_>,
) -> Result<(Vec<StoreOperation>, Option<String>), RecordRefusal> {
    match edit {
        RecordEdit::DeleteRoutine { routine } => {
            let entries = routine_of(records, routine)?;
            let prefix = format!("routine_step.{}.", entries.keys.id);
            let mut operations = vec![remove(&entries.keys.section)];
            for name in store.start().span_names() {
                let lower = name.to_ascii_lowercase();
                if lower.starts_with(&prefix) && !operations.contains(&remove(&lower)) {
                    operations.push(remove(&lower));
                }
            }
            let target = TileTarget::Routine(entries.keys.id.clone());
            operations.extend(away_from(store, &target, None));
            for hive in store.hives() {
                if hive.rebuild.as_deref() == Some(entries.keys.id.as_str()) {
                    let section = format!("hive.{}", hive.id);
                    operations.push(remove_key(&section, "rebuild"));
                    if hive.reopen.is_some() {
                        operations.push(remove_key(&section, "reopen"));
                    }
                }
            }
            Ok((operations, None))
        }
        RecordEdit::DeleteCommand { command } => {
            let written = find(records, command).ok_or(RecordRefusal::Missing)?;
            let runs_it = |target: Option<&str>| {
                target.is_some_and(|target| target.eq_ignore_ascii_case(&written.section))
            };
            let user = records.routines.iter().find(|routine| {
                routine
                    .steps
                    .iter()
                    .any(|step| runs_it(step.keys.value("target")))
            });
            if let Some(routine) = user {
                return Err(RecordRefusal::InUse(routine.keys.section.clone()));
            }
            let target = TileTarget::Command(written.id.clone());
            let mut operations = vec![remove(&written.section)];
            operations.extend(away_from(store, &target, None));
            Ok((operations, None))
        }
        RecordEdit::CommandToRoutine { command } => {
            let written = find(records, command).ok_or(RecordRefusal::Missing)?;
            let kind = written
                .value("kind")
                .unwrap_or_default()
                .to_ascii_lowercase();
            if !matches!(kind.as_str(), "open" | "run" | "action") {
                return Err(RecordRefusal::NotAllowed);
            }
            let routine_id = ids.draw();
            let routine = format!("routine.{routine_id}");
            let step = format!("routine_step.{routine_id}.{}", ids.draw());
            let on_routine =
                |key: &str| matches!(key, "name" | "origin") || ICON_KEYS.contains(&key);
            let mut routine_lines = vec![format!("[{routine}]")];
            let mut step_lines = vec![format!("[{step}]"), "order = 1".to_owned()];
            for (key, value) in &written.keys {
                let lines = if on_routine(key) {
                    &mut routine_lines
                } else {
                    &mut step_lines
                };
                lines.push(format!("{key} = {value}"));
            }
            let mut operations = vec![
                insert(
                    routine.clone(),
                    routine_lines,
                    Some(written.section.clone()),
                ),
                insert(step, step_lines, Some(routine.clone())),
                remove(&written.section),
            ];
            let target = TileTarget::Command(written.id.clone());
            let into = TileTarget::Routine(routine_id);
            operations.extend(away_from(store, &target, Some(&into)));
            Ok((operations, Some(routine)))
        }
        _ => Err(RecordRefusal::NotAllowed),
    }
}

/// The tiles running `target` removed, or pointed at `into`, and the
/// Quickbar written without it, or with `into` in its place.
fn away_from(
    store: &SettingsStore,
    target: &TileTarget,
    into: Option<&TileTarget>,
) -> Vec<StoreOperation> {
    let mut operations = Vec::new();
    for tile in &store.start().tiles {
        if tile.target.as_ref() != Some(target) {
            continue;
        }
        let section = format!("tile.{}", tile.id);
        operations.push(match into {
            Some(into) => StoreOperation::SetKey {
                section,
                key: "target".to_owned(),
                value: into.to_text(),
            },
            None => remove(&section),
        });
    }
    if let Some(band) = &store.look().start_band {
        let entry = band_entry(target);
        if band.contains(&entry) {
            let written: Vec<BandEntry> = band
                .iter()
                .filter_map(|held| match into {
                    _ if *held != entry => Some(held.clone()),
                    Some(into) => Some(band_entry(into)),
                    None => None,
                })
                .collect();
            operations.push(Edit::Band(written).operation());
        }
    }
    operations
}

fn band_entry(target: &TileTarget) -> BandEntry {
    match target {
        TileTarget::Routine(id) => BandEntry::Routine(id.clone()),
        TileTarget::Command(id) => BandEntry::Command(id.clone()),
        other => BandEntry::Unreadable(other.to_text()),
    }
}
