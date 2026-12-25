//! A setup file's routines, after its commands. Each step's command is the
//! one its import mapped to; a step naming a command the file does not hold,
//! or a hive, takes its whole routine out, never a step of it. A screen a
//! step names becomes the position its stub gives. A routine equal to one
//! the person has (the same fingerprint and name, its commands as mapped) is
//! used instead of a copy; any other arrives with fresh ids for it and its
//! steps, `finish_on` following its step, and its shortcut only when the
//! chord screen lets it through. Steps are found by their routine once, so a
//! large file plans in one pass.

// -- Std Imports --
use std::collections::HashMap;

// -- Crate Imports --
use super::import::{ImportPlan, ImportRun, LeftOut};
use super::import_chords::{ChordHolder, ChordScreen};
use super::import_records::{Map, insert, lines_of, marked, stub_position};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::settings::SettingsStore;
use crate::config::start::{IdDrawer, StepRun};

/// Plan the file's routines into `plan`, mapping each in `map`.
pub(super) fn plan_routines(
    store: &SettingsStore,
    document: &IniDocument,
    bundle: &SettingsStore,
    (ids, chords): (&mut IdDrawer<'_>, &mut ChordScreen),
    map: &mut Map,
    plan: &mut ImportPlan,
) {
    let mut steps_of: HashMap<String, Vec<&IniSection>> = HashMap::new();
    for section in document.sections() {
        let lower = section.name.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("routine_step.") {
            let routine = rest.split('.').next().unwrap_or_default().to_owned();
            steps_of.entry(routine).or_default().push(section);
        }
    }
    let read: HashMap<&str, _> = bundle
        .start()
        .routines()
        .iter()
        .map(|routine| (routine.id.as_str(), routine))
        .collect();
    for section in document.sections() {
        let name = section.name.to_ascii_lowercase();
        let Some(id) = name.strip_prefix("routine.").filter(|id| !id.contains('.')) else {
            continue;
        };
        let steps = steps_of.remove(id).unwrap_or_default();
        let record = read.get(id).filter(|routine| routine.usable);
        let rewrite = |key: &str, value: &str| -> Option<Option<String>> {
            let lower = value.to_ascii_lowercase();
            match key {
                "target" if lower.starts_with("command.") => Some(Some(map.get(&lower)?)),
                "target" if lower.starts_with("hive.") => None,
                "screen" if lower.starts_with("screen.") => Some(stub_position(document, &lower)),
                "member" => Some(None),
                _ => Some(Some(value.to_owned())),
            }
        };
        let mut scratch = ImportPlan::default();
        let mut written: Vec<(String, Vec<String>)> = Vec::new();
        let routine_section = format!("routine.{}", ids.draw());
        let routine_id = routine_section["routine.".len()..].to_owned();
        let mut whole = record.is_some();
        let mut step_ids: HashMap<String, String> = HashMap::new();
        for step in &steps {
            let step_id = step.name.rsplit('.').next().unwrap_or_default();
            let fresh_id = ids.draw();
            let header = format!("routine_step.{routine_id}.{fresh_id}");
            match lines_of(step, &header, map, &mut scratch, &rewrite) {
                Some(lines) => written.push((header, lines)),
                None => whole = false,
            }
            step_ids.insert(step_id.to_ascii_lowercase(), fresh_id);
        }
        let Some(record) = record.filter(|_| whole) else {
            plan.leave_out(LeftOut::Unresolved, 1 + steps.len());
            continue;
        };
        let holder = ChordHolder::Routine {
            id: routine_id.clone(),
            name: record.name.clone(),
        };
        let mut chord_left_out = Vec::new();
        let finish = |key: &str, value: &str| -> Option<Option<String>> {
            Some(match key {
                "finish_on" => step_ids.get(&value.to_ascii_lowercase()).cloned(),
                "hotkey" => None,
                _ => Some(value.to_owned()),
            })
        };
        let Some(mut routine_lines) =
            lines_of(section, &routine_section, map, &mut scratch, &finish)
        else {
            continue;
        };
        if let Some(same) = same_routine(store, &routine_lines, &written) {
            map.put(&name, same);
            continue;
        }
        let shortcut = section.entry("hotkey").map(|entry| entry.value.trim());
        if let Some(value) = shortcut.filter(|value| !value.is_empty()) {
            if let Some(chord) = chords.take(holder, value, &mut chord_left_out) {
                routine_lines.push(format!("hotkey = {chord}"));
            }
        }
        plan.absorb(scratch);
        plan.left_out.extend(chord_left_out);
        plan.operations
            .push(insert(&routine_section, marked(routine_lines)));
        for (header, lines) in written {
            plan.operations.push(insert(&header, lines));
        }
        plan.runs
            .extend(record.steps.iter().filter_map(|step| match &step.run {
                // A routine asks before it first runs, whatever its steps do.
                StepRun::Do(run) => Some(ImportRun { run: run.clone(), asks: true }),
                _ => None,
            }));
        map.put(&name, routine_section);
        plan.routines += 1;
    }
    let orphans: usize = steps_of.values().map(Vec::len).sum();
    plan.leave_out(LeftOut::Unresolved, orphans);
}

/// The person's routine equal to the one `routine` and `steps` write, by
/// fingerprint and name, as its section.
fn same_routine(
    store: &SettingsStore,
    routine: &[String],
    steps: &[(String, Vec<String>)],
) -> Option<String> {
    let mut text = routine.join("\n");
    for (_, lines) in steps {
        text.push('\n');
        text.push_str(&lines.join("\n"));
    }
    let scratch = SettingsStore::from_bytes(Some(text.as_bytes()), &mut Vec::new()).ok()?;
    let candidate = scratch.start().routines().first()?;
    store
        .start()
        .routines()
        .iter()
        .find(|held| held.fingerprint == candidate.fingerprint && held.name == candidate.name)
        .map(|held| format!("routine.{}", held.id))
}
