//! Writing `install.ini` through the shipped sequence with no save point, as
//! `state.ini` is written: each key the record names is set or removed in
//! place, a module's section goes once the record no longer lists its
//! program, and every other line, an unknown section or key included, stays
//! as it was. A record holding a name that is not bare, or a value that
//! would break a line, is refused whole before anything is written.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::{
    InstallRecord, KEY_DESKTOP, KEY_FILES, KEY_FOLDER, KEY_INSTALLED_AT, KEY_INSTALLING, KEY_LANGUAGE, KEY_SCHEMA,
    KEY_SETTINGS_SCHEMA, KEY_SHA256, KEY_SHORTCUT, KEY_UPDATED_AT, KEY_VERSION, PROGRAM_PREFIX, SECTION_INSTALL,
    MODULE_PROGRAMS, is_bare_file_name, is_bare_shortcut_name, is_program_token,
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
    let operations = record_operations(record)?;
    let paths = SettingsPaths {
        settings_file: path.to_path_buf(),
        backup_directory: None,
    };
    for _ in 0..2 {
        let current = read_settings_bytes(path).map_err(|error| error.to_string())?;
        let snapshot = snapshot_with(current, &operations, HEADER)?;
        match save_without_save_points(&paths, &snapshot) {
            SaveOutcome::Saved { .. } => return Ok(()),
            SaveOutcome::ChangedOnDisk { .. } => continue,
            SaveOutcome::Refused(refused) => return Err(format!("{refused:?}")),
            SaveOutcome::Failed(failed) => return Err(format!("{failed:?}")),
        }
    }
    Err("install.ini kept changing while it was saved".to_owned())
}

/// The operations that write `record`, or why it cannot be written.
fn record_operations(record: &InstallRecord) -> Result<Vec<StoreOperation>, String> {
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
        operations.extend([
            set(&section, KEY_VERSION, program.version.clone()),
            set(&section, KEY_SETTINGS_SCHEMA, program.settings_schema.to_string()),
            set(&section, KEY_FILES, program.files.join(", ")),
            optional(&section, KEY_SHORTCUT, Some(program.shortcuts.join(", ")).filter(|names| !names.is_empty()).as_ref()),
            optional(&section, KEY_DESKTOP, program.desktop.as_ref()),
            set(&section, KEY_SHA256, program.sha256.clone()),
        ]);
    }
    // A module's program the record no longer lists was taken away: its
    // section goes with it.
    let listed = |token: &str| record.programs.iter().any(|program| program.token == token);
    for module in MODULE_PROGRAMS.iter().filter(|module| !listed(module.token)) {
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
