//! The editors' changes as store operations, built against the file as it is
//! now. A change names its record by section and sets or removes only the
//! keys it owns. No change may leave a usable routine or command unusable:
//! one that would is refused whole (`usable_guard`). Steps are in
//! `step_edits`, deletions and "Make it a routine" in `removals`. A step
//! placed on a screen other than the main one names that screen by its
//! record, drawn in the same commit when the file holds none for it.

// -- Crate Imports --
use super::entries::editor_records;
use super::record_helpers::{find, insert, set_keys};
use super::usable_guard::breaks_a_record;
use super::{removals, step_edits};
use crate::config::hives::{SeenScreen, record_screens};
use crate::config::settings::{BackupPin, SettingsStore, StoreOperation};
use crate::config::start::record_id::{IdDrawer, IdSource};

/// How many records a change removes before a save point is pinned first.
const LARGE_REMOVAL: usize = 10;

/// One change an editor makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordEdit {
    /// A routine with no steps yet.
    NewRoutine {
        name: String,
    },
    /// A whole quick command, its keys `kind` first.
    NewCommand {
        keys: Vec<(String, String)>,
    },
    /// Set (`Some`) or remove (`None`) keys of one record, together.
    SetKeys {
        record: String,
        keys: Vec<(String, Option<String>)>,
    },
    /// Replace a record's numbered arguments.
    SetArguments {
        record: String,
        arguments: Vec<String>,
    },
    /// A whole step, after `after` or at the end.
    AddStep {
        routine: String,
        after: Option<String>,
        keys: Vec<(String, String)>,
    },
    MoveStep {
        routine: String,
        step: String,
        down: bool,
    },
    DuplicateStep {
        routine: String,
        step: String,
    },
    RemoveStep {
        routine: String,
        step: String,
    },
    DeleteRoutine {
        routine: String,
    },
    DeleteCommand {
        command: String,
    },
    /// A routine of one step running what the command ran, in its place on
    /// tiles and in the side panel; the command goes.
    CommandToRoutine {
        command: String,
    },
    /// A step's window placed in `zone` on `screen` (the main one when
    /// `None`), or where the app puts it when `zone` is `None`.
    PlaceStep {
        step: String,
        zone: Option<String>,
        screen: Option<SeenScreen>,
    },
}

/// Why an editor change was not made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordRefusal {
    /// What it names is no longer in the file.
    Missing,
    NothingChanged,
    /// It would leave this usable record unable to run.
    WouldBreak(String),
    /// The command is still run by this routine.
    InUse(String),
    /// The change does not apply to what it names.
    NotAllowed,
}

/// A change as operations, with the record it made, if any, and the save
/// point it calls for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordStep {
    pub operations: Vec<StoreOperation>,
    pub created: Option<String>,
    pub pin: Option<BackupPin>,
}

/// Build `edit` against `store`. New ids come from `source`, avoiding every
/// record's and every id in `held_ids`.
pub fn record_operations(
    store: &SettingsStore,
    edit: &RecordEdit,
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> Result<RecordStep, RecordRefusal> {
    let records = editor_records(store);
    let mut ids = IdDrawer::new(source, store.start().span_names(), held_ids);
    let (operations, created) = match edit {
        RecordEdit::NewRoutine { name } => {
            let section = format!("routine.{}", ids.draw());
            let mut lines = vec![format!("[{section}]")];
            if !name.trim().is_empty() {
                lines.push(format!("name = {}", name.trim()));
            }
            (vec![insert(section.clone(), lines, None)], Some(section))
        }
        RecordEdit::NewCommand { keys } => {
            let section = format!("command.{}", ids.draw());
            let mut lines = vec![format!("[{section}]")];
            lines.extend(keys.iter().map(|(key, value)| format!("{key} = {value}")));
            (vec![insert(section.clone(), lines, None)], Some(section))
        }
        RecordEdit::SetKeys { record, keys } => {
            let written = find(&records, record).ok_or(RecordRefusal::Missing)?;
            (set_keys(written, keys), None)
        }
        RecordEdit::SetArguments { record, arguments } => {
            let written = find(&records, record).ok_or(RecordRefusal::Missing)?;
            let mut keys: Vec<(String, Option<String>)> = written
                .argument_keys()
                .into_iter()
                .map(|key| (key, None))
                .collect();
            for (index, argument) in arguments.iter().enumerate() {
                let key = format!("argument.{}", index + 1);
                keys.retain(|(held, _)| *held != key);
                keys.push((key, Some(argument.clone())));
            }
            (set_keys(written, &keys), None)
        }
        RecordEdit::PlaceStep { step, zone, screen } => {
            let written = find(&records, step).ok_or(RecordRefusal::Missing)?;
            let mut operations = Vec::new();
            let named = match (zone, screen) {
                (Some(_), Some(screen)) => {
                    let screens = std::slice::from_ref(screen);
                    let id = record_screens(screens, &mut ids, &mut operations).remove(0);
                    Some(format!("screen.{id}"))
                }
                _ => None,
            };
            let keys = [
                ("zone".to_owned(), zone.clone()),
                ("rect".to_owned(), None),
                ("screen".to_owned(), named),
            ];
            operations.extend(set_keys(written, &keys));
            (operations, None)
        }
        RecordEdit::DuplicateStep { routine, step } => {
            let duplicate = step_edits::duplicate_of(&records, routine, step)?;
            return record_operations(store, &duplicate, source, held_ids);
        }
        RecordEdit::AddStep { .. }
        | RecordEdit::MoveStep { .. }
        | RecordEdit::RemoveStep { .. } => step_edits::step_operations(&records, edit, &mut ids)?,
        RecordEdit::DeleteRoutine { .. }
        | RecordEdit::DeleteCommand { .. }
        | RecordEdit::CommandToRoutine { .. } => {
            removals::removal_operations(store, &records, edit, &mut ids)?
        }
    };
    if operations.is_empty() {
        return Err(RecordRefusal::NothingChanged);
    }
    if let Some(broken) = breaks_a_record(store, &operations) {
        return Err(RecordRefusal::WouldBreak(broken));
    }
    let removed = operations
        .iter()
        .filter(|operation| matches!(operation, StoreOperation::RemoveRecord { .. }))
        .count();
    Ok(RecordStep {
        operations,
        created,
        pin: (removed >= LARGE_REMOVAL).then_some(BackupPin::LargeDelete),
    })
}
