//! Writing `install.ini` through the shipped sequence with no save point, as
//! `state.ini` is written: each key the record names is set or removed in
//! place, a module's section goes once the record no longer lists it, and
//! every other line, an unknown section or key included, stays as it was. A
//! record holding a name that is not bare, or a value that would break a
//! line, is refused whole before anything is written.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::{
    InstallRecord, KEY_DESKTOP, KEY_FILES, KEY_FOLDER, KEY_INSTALLED_AT, KEY_INSTALLING, KEY_LANGUAGE,
    KEY_LOOK_FOR_UPDATES, KEY_MODULES_OFFERED, KEY_SCHEMA, KEY_SETTINGS_SCHEMA, KEY_SHA256, KEY_SHORTCUT, KEY_UPDATED_AT, KEY_VERSION,
    MODULE_PROGRAMS, ModuleProgram, PROGRAM_PREFIX, SECTION_INSTALL, is_bare_file_name, is_bare_shortcut_name,
    is_program_token,
};
use crate::config::settings::{
    SaveOutcome, SettingsPaths, StoreOperation, read_settings_bytes, save_without_save_points,
};
use crate::config::state_file::{format_instant, snapshot_with};

/// The line a fresh `install.ini` starts with.
const HEADER: &str = "; Hexway's installer keeps here what it installed in this folder. Uninstall removes it last.";

/// Write `record` into the `install.ini` at `path`, keeping every line it
/// does not name. A file another writer changed meanwhile is read again once.
pub fn save_install_record(path: &Path, record: &InstallRecord) -> Result<(), String> {
    write_operations(path, &record_operations(record, &MODULE_PROGRAMS)?)
}

/// Apply `operations` to the `install.ini` at `path`, as `save_install_record`
/// does.
pub(super) fn write_operations(path: &Path, operations: &[StoreOperation]) -> Result<(), String> {
    let paths = SettingsPaths {
        settings_file: path.to_path_buf(),
        backup_directory: None,
    };
    for _ in 0..2 {
        let current = read_settings_bytes(path).map_err(|error| error.to_string())?;
        let snapshot = snapshot_with(current, operations, HEADER)?;
        match save_without_save_points(&paths, &snapshot) {
            SaveOutcome::Saved { .. } => return Ok(()),
            SaveOutcome::ChangedOnDisk { .. } => continue,
            SaveOutcome::Refused(refused) => return Err(format!("{refused:?}")),
            SaveOutcome::Failed(failed) => return Err(format!("{failed:?}")),
        }
    }
    Err("install.ini kept changing while it was saved".to_owned())
}

/// The operations that write `record`, or why it cannot be written, from a
/// writer that knows `modules`: the section of any other is left alone.
pub(super) fn record_operations(record: &InstallRecord, modules: &[ModuleProgram]) -> Result<Vec<StoreOperation>, String> {
    if let Some(token) = record.modules_offered.iter().find(|token| !is_program_token(token)) {
        return Err(format!("{token} cannot name a module"));
    }
    let offered = record.modules_offered.join(", ");
    let looks = record.look_for_updates.map(|on| if on { "on" } else { "off" }.to_owned());
    let mut operations = vec![
        set(SECTION_INSTALL, KEY_SCHEMA, record.schema.to_string()),
        optional(SECTION_INSTALL, KEY_FOLDER, record.folder.as_ref()),
        optional(SECTION_INSTALL, KEY_VERSION, Some(&record.version).filter(|version| !version.is_empty())),
        instant(KEY_INSTALLED_AT, record.installed_at),
        instant(KEY_UPDATED_AT, record.updated_at),
        match &record.installing {
            Some(version) => set(SECTION_INSTALL, KEY_INSTALLING, version.clone()),
            None => remove(SECTION_INSTALL, KEY_INSTALLING),
        },
        optional(SECTION_INSTALL, KEY_LANGUAGE, record.language.as_ref()),
        optional(SECTION_INSTALL, KEY_LOOK_FOR_UPDATES, looks.as_ref()),
        optional(SECTION_INSTALL, KEY_MODULES_OFFERED, Some(&offered).filter(|tokens| !tokens.is_empty())),
    ];
    for program in &record.programs {
        if !is_program_token(&program.token) {
            return Err(format!("{} cannot name a program", program.token));
        }
        if let Some(name) = program.files.iter().find(|name| !is_bare_file_name(name)) {
            return Err(format!("{name} is not a bare file name"));
        }
        let links = program.shortcuts.iter().chain(&program.desktop);
        if let Some(name) = links.into_iter().find(|name| !is_bare_shortcut_name(name)) {
            return Err(format!("{name} is not a bare shortcut name"));
        }
        let section = format!("{PROGRAM_PREFIX}{}", program.token);
        // No blank value can be written: a key with none is left out.
        let filled = |key: &str, value: String| optional(&section, key, Some(&value).filter(|value| !value.is_empty()));
        operations.extend([
            filled(KEY_VERSION, program.version.clone()),
            set(&section, KEY_SETTINGS_SCHEMA, program.settings_schema.to_string()),
            filled(KEY_FILES, program.files.join(", ")),
            filled(KEY_SHORTCUT, program.shortcuts.join(", ")),
            optional(&section, KEY_DESKTOP, program.desktop.as_ref()),
            filled(KEY_SHA256, program.sha256.clone()),
        ]);
    }
    // A module the record no longer lists was taken away: its section goes
    // with it.
    let listed = |token: &str| record.programs.iter().any(|program| program.token == token);
    for module in modules.iter().filter(|module| !listed(module.token)) {
        operations.push(StoreOperation::RemoveRecord { section: format!("{PROGRAM_PREFIX}{}", module.token) });
    }
    let broken = operations.iter().find_map(|operation| match operation {
        StoreOperation::SetKey { key, value, .. } if value.chars().any(char::is_control) => Some(key.clone()),
        _ => None,
    });
    match broken {
        Some(key) => Err(format!("the value of {key} would break its line")),
        None => Ok(operations),
    }
}

fn instant(key: &str, instant: Option<i64>) -> StoreOperation {
    match instant.and_then(format_instant) {
        Some(text) => set(SECTION_INSTALL, key, text),
        None => remove(SECTION_INSTALL, key),
    }
}

/// `key` set to `value`, or removed when there is none.
fn optional(section: &str, key: &str, value: Option<&String>) -> StoreOperation {
    match value {
        Some(value) => set(section, key, value.clone()),
        None => remove(section, key),
    }
}

fn set(section: &str, key: &str, value: String) -> StoreOperation {
    StoreOperation::SetKey { section: section.to_owned(), key: key.to_owned(), value }
}

fn remove(section: &str, key: &str) -> StoreOperation {
    StoreOperation::RemoveKey { section: section.to_owned(), key: key.to_owned() }
}
