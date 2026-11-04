//! The loaders of Hexway's two files: `config.ini`, read and never written,
//! and `settings.ini`, read into a session. Loading never fails: a missing or
//! undecodable file runs on defaults, and every problem is reported on stderr
//! while the rest of the file still applies.

// -- Std Imports --
use std::io::ErrorKind;
use std::path::Path;

// -- Crate Imports --
use super::diagnostic::{self, FilePolicy, report_lines};
use super::paths::{CONFIG_FILE_NAME, SETTINGS_FILE_NAME};
use super::{
    ConfigFile, SettingsPaths, SettingsSession, SettingsStore, StoreSource, decode, ini, mapping,
    read_settings_bytes,
};

// ##############
// # config.ini #
// ##############

/// Load `config.ini`, degrading to defaults on every failure, and return the
/// bytes it was read from so a later reload can tell whether it changed.
///
/// Infallible to its caller by design: a missing file is a silent first-run
/// default (with a friendly hint), an unreadable or undecodable file logs
/// house-style and still returns a running config, and every faulty line is
/// reported while the rest of the file applies. It never opens the file for
/// writing, so it can never clobber the user's file.
pub fn load(path: &Path) -> (ConfigFile, Option<Vec<u8>>) {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(read_error) if read_error.kind() == ErrorKind::NotFound => {
            eprintln!(
                "hexway: no config at {}; using defaults (create it to customise)",
                path.display()
            );
            return (ConfigFile::default(), None);
        }
        Err(read_error) => {
            eprintln!(
                "hexway: could not read config at {}: {read_error}; using defaults",
                path.display()
            );
            return (ConfigFile::default(), None);
        }
    };
    let config_file = match decode::decode(&bytes) {
        Ok(text) => {
            let mut diagnostics = Vec::new();
            let document = ini::parse(&text, &mut diagnostics);
            let config_file = mapping::map_document(&document, &mut diagnostics);
            print_report(CONFIG_FILE_NAME, FilePolicy::ConfigFile, diagnostics);
            config_file
        }
        Err(undecodable) => {
            eprintln!(
                "hexway: config at {} {undecodable}. Using defaults",
                path.display()
            );
            ConfigFile::default()
        }
    };
    (config_file, Some(bytes))
}

/// Read `config.ini` again after it changed while Hexway runs. A file that sets
/// a section aside, or does not decode at all, is half-saved as often as it is
/// meant, so the last good one stays: `None`, with the problems reported.
/// Anything else applies exactly as it would at startup: a repeated section or
/// key keeps its first copy, a line outside any section is skipped, and a bad
/// value falls back, each reported. A deleted file applies as defaults.
pub fn reload_config_file(bytes: Option<&[u8]>) -> Option<ConfigFile> {
    let Some(bytes) = bytes else {
        return Some(ConfigFile::default());
    };
    let text = match decode::decode(bytes) {
        Ok(text) => text,
        Err(undecodable) => {
            eprintln!("hexway: config.ini {undecodable}; keeping the last good config.ini");
            return None;
        }
    };
    let mut diagnostics = Vec::new();
    let document = ini::parse(&text, &mut diagnostics);
    let sets_a_section_aside = diagnostics
        .iter()
        .any(|diagnostic| diagnostic.kind.sets_a_section_aside());
    if sets_a_section_aside {
        print_report(CONFIG_FILE_NAME, FilePolicy::ConfigFile, diagnostics);
        eprintln!(
            "hexway: config.ini sets a section aside (above); keeping the last good config.ini \
             until the whole file reads"
        );
        return None;
    }
    let config_file = mapping::map_document(&document, &mut diagnostics);
    print_report(CONFIG_FILE_NAME, FilePolicy::ConfigFile, diagnostics);
    Some(config_file)
}

// ################
// # settings.ini #
// ################

/// Load `settings.ini` into a session. A temporary file a save left behind is
/// deleted unread. Nothing is ever written here: a missing file stays missing
/// until the first in-app change, and a file that could not be read is never
/// saved over for the rest of the session.
pub fn load_settings(paths: Option<&SettingsPaths>) -> SettingsSession {
    let Some(paths) = paths else {
        eprintln!("hexway: %APPDATA% is unset; settings are not read or saved");
        return SettingsSession::new(SettingsStore::empty(StoreSource::Unavailable), None, false);
    };
    let backups_available = paths.backup_directory.is_some();
    let _ = std::fs::remove_file(paths.temporary_file());

    let failed_to_load = |reason: &dyn std::fmt::Display| {
        eprintln!(
            "hexway: could not read settings at {}: {reason}; using config.ini and the presets",
            paths.settings_file.display()
        );
        SettingsSession::new(
            SettingsStore::empty(StoreSource::FailedToLoad),
            None,
            backups_available,
        )
    };
    let bytes = match read_settings_bytes(&paths.settings_file) {
        Ok(bytes) => bytes,
        Err(error) => return failed_to_load(&error),
    };
    let mut diagnostics = Vec::new();
    match SettingsStore::from_bytes(bytes.as_deref(), &mut diagnostics) {
        Ok(store) => {
            print_report(SETTINGS_FILE_NAME, FilePolicy::SettingsFile, diagnostics);
            SettingsSession::new(store, bytes, backups_available)
        }
        Err(undecodable) => failed_to_load(&undecodable),
    }
}

/// Print one file's report.
pub(super) fn print_report(file_name: &str, policy: FilePolicy, diagnostics: Vec<diagnostic::Diagnostic>) {
    for line in report_lines(file_name, policy, diagnostics) {
        eprintln!("{line}");
    }
}
