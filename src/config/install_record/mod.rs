//! `install.ini`, beside the installed programs: the record of what an
//! install placed in that folder. `[install]` holds the record's schema, the
//! folder it was written for, the installed version, when it was installed
//! and last updated, the language Setup showed when the person chose another
//! than Windows', their answer on looking for updates, the modules a finished
//! Setup put before the person, and, while an install is under way,
//! `installing` with the version it places;
//! `[program.<token>]` holds each program's version, the settings schema it
//! writes, its files, its Start menu entries and desktop shortcut (each
//! absent when there is none) and its SHA-256. A module that is part of
//! Hexway's own program has its section too, which names that program and its
//! SHA-256: a Setup too old to know the module writes them back as it read
//! them, and would fail on a blank one. The record is the truth; the Installed
//! apps entry is only its projection. Every name it holds is a bare name
//! checked before use. The folder counts only for the record that sits in it: a
//! record naming another folder was copied or moved, and one without a folder,
//! as the first installs wrote it, belongs to the default folder alone. Unknown
//! sections and keys survive every write.

// Submodules.
mod apps_entry_values;
mod bare_name;
#[cfg(test)]
mod install_record_tests;
mod licence_files;
mod module_programs;
mod module_set;
#[cfg(test)]
mod older_setup_tests;
mod record_write;

pub use apps_entry_values::{
    AppsEntryValue, HEXWAY_PROGRAM, HEXWAY_SHORTCUT, QUIET_ARGUMENT, UNINSTALL_ARGUMENT, apps_entry_values,
};
pub use bare_name::{is_bare_file_name, is_bare_shortcut_name};
pub use licence_files::{LICENCE_FILE, LICENCE_FILES, THIRD_PARTY_FILE};
pub use module_programs::{HEXBOARD_PROGRAM, MODULE_PROGRAMS, ModuleEntry, ModuleProgram, product_folder_names};
#[cfg(test)]
pub use module_programs::{HEXPICK_PROGRAM, HEXSPAN_PROGRAM};
pub use module_set::{Module, ModuleSet};
pub use record_write::save_install_record;

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::decode::decode;
use super::ini::{IniDocument, parse};
use super::settings::read_settings_bytes;
use super::state_file::parse_instant;
use super::values::parse_bool;

/// The record's file name, inside the install folder.
pub const INSTALL_RECORD_FILE_NAME: &str = "install.ini";

/// The schema this build writes and reads.
pub const INSTALL_RECORD_SCHEMA: u32 = 1;

/// The `settings.ini` schema this build writes, as a program's record names
/// it.
pub const SETTINGS_SCHEMA: u32 = 1;

const SECTION_INSTALL: &str = "install";
const PROGRAM_PREFIX: &str = "program.";
const KEY_SCHEMA: &str = "schema";
const KEY_VERSION: &str = "version";
const KEY_INSTALLED_AT: &str = "installed_at";
const KEY_UPDATED_AT: &str = "updated_at";
const KEY_INSTALLING: &str = "installing";
const KEY_LANGUAGE: &str = "language";
const KEY_LOOK_FOR_UPDATES: &str = "look_for_updates";
const KEY_MODULES_OFFERED: &str = "modules_offered";
const KEY_FOLDER: &str = "folder";
const KEY_SETTINGS_SCHEMA: &str = "settings_schema";
const KEY_FILES: &str = "files";
const KEY_SHORTCUT: &str = "shortcut";
const KEY_DESKTOP: &str = "desktop";
const KEY_SHA256: &str = "sha256";

/// What `install.ini` records.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstallRecord {
    /// `[install] schema`; absent reads as 1.
    pub schema: u32,
    /// The folder the record was written for, in full, as the file system
    /// resolves it; absent in a record of the first installs, which went in
    /// the default folder only.
    pub folder: Option<String>,
    /// The installed version; empty, and left out of the file, while a fresh
    /// install is under way and nothing is installed yet.
    pub version: String,
    /// Seconds since 1970 UTC.
    pub installed_at: Option<i64>,
    pub updated_at: Option<i64>,
    /// The version an install in progress places. While it is set, each
    /// program's files are the old and new lists together.
    pub installing: Option<String>,
    /// The language chosen in Setup when it differs from the one Windows
    /// shows: Hexway takes it on its first run, and writes it with the
    /// first settings it saves.
    pub language: Option<String>,
    /// The person's answer in Setup on looking for updates; none when no Setup
    /// asked yet. Hexway takes it into its settings once.
    pub look_for_updates: Option<bool>,
    /// The tokens of the modules a finished Setup put before the person to add
    /// or leave out; a record of an older Setup has none.
    pub modules_offered: Vec<String>,
    pub programs: Vec<ProgramRecord>,
}

/// One `[program.<token>]` section.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProgramRecord {
    /// Lower-case ASCII letters and digits: `hexway`.
    pub token: String,
    pub version: String,
    /// The `settings.ini` schema this program writes.
    pub settings_schema: u32,
    /// Bare file names inside the install folder; Hexway's own program for a
    /// module that is part of it.
    pub files: Vec<String>,
    /// Bare `.lnk` names inside the Start menu's Programs folder, one per
    /// entry the program has there; none when the person declined them.
    pub shortcuts: Vec<String>,
    /// A bare `.lnk` name on the person's desktop; absent when there is none.
    pub desktop: Option<String>,
    /// 64 lower-case hex digits.
    pub sha256: String,
}

/// What reading `install.ini` found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallRecordRead {
    Absent,
    /// The file is there but cannot be read or decoded.
    Unreadable(String),
    /// The record, and every name it held that is not a bare name, left out
    /// of it.
    Here { record: InstallRecord, refused_names: Vec<String> },
}

impl InstallRecord {
    /// Whether an install stopped before it made the record exact.
    pub fn interrupted(&self) -> bool {
        self.installing.is_some()
    }

    /// Whether the record lists `module` in the install.
    pub fn lists(&self, module: &ModuleProgram) -> bool {
        self.programs.iter().any(|program| program.token == module.token)
    }
}

/// Whether `token` can name a program section.
pub(in crate::config) fn is_program_token(token: &str) -> bool {
    !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

/// The program token a `[program.<token>]` section name carries.
fn program_token(section_name: &str) -> Option<String> {
    let prefix = section_name.get(..PROGRAM_PREFIX.len())?;
    let token = section_name[PROGRAM_PREFIX.len()..].to_ascii_lowercase();
    (prefix.eq_ignore_ascii_case(PROGRAM_PREFIX) && is_program_token(&token)).then_some(token)
}

/// The program tokens `text` lists, any other word left out.
fn tokens_in(text: &str) -> Vec<String> {
    let words = text.split(',').map(|word| word.trim().to_ascii_lowercase());
    words.filter(|word| is_program_token(word)).collect()
}

/// Read the `install.ini` at `path`.
pub fn load_install_record(path: &Path) -> InstallRecordRead {
    let bytes = match read_settings_bytes(path) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return InstallRecordRead::Absent,
        Err(error) => return InstallRecordRead::Unreadable(error.to_string()),
    };
    match decode(&bytes) {
        Ok(text) => {
            let (record, refused_names) = record_of(&parse(&text, &mut Vec::new()));
            InstallRecordRead::Here { record, refused_names }
        }
        Err(undecodable) => InstallRecordRead::Unreadable(undecodable.to_string()),
    }
}

/// The record `document` holds, and the names it refused.
fn record_of(document: &IniDocument) -> (InstallRecord, Vec<String>) {
    let install = |key: &str| {
        document
            .section(SECTION_INSTALL)
            .and_then(|section| section.entry(key))
            .map(|entry| entry.value.trim().to_owned())
    };
    let mut refused_names = Vec::new();
    let programs = document
        .sections()
        .iter()
        .filter_map(|section| {
            let token = program_token(&section.name)?;
            let value = |key: &str| section.entry(key).map(|entry| entry.value.trim().to_owned()).unwrap_or_default();
            let mut names_in = |key: &str, bare: fn(&str) -> bool| {
                let mut names = Vec::new();
                for name in value(key).split(',').map(str::trim).filter(|name| !name.is_empty()) {
                    if bare(name) {
                        names.push(name.to_owned());
                    } else {
                        refused_names.push(name.to_owned());
                    }
                }
                names
            };
            let files = names_in(KEY_FILES, is_bare_file_name);
            let shortcuts = names_in(KEY_SHORTCUT, is_bare_shortcut_name);
            let desktop = names_in(KEY_DESKTOP, is_bare_shortcut_name).into_iter().next();
            Some(ProgramRecord {
                token,
                version: value(KEY_VERSION),
                settings_schema: value(KEY_SETTINGS_SCHEMA).parse().unwrap_or(1),
                files,
                shortcuts,
                desktop,
                sha256: value(KEY_SHA256).to_ascii_lowercase(),
            })
        })
        .collect();
    let record = InstallRecord {
        schema: install(KEY_SCHEMA).and_then(|text| text.parse().ok()).unwrap_or(1),
        folder: install(KEY_FOLDER).filter(|text| !text.is_empty()),
        version: install(KEY_VERSION).unwrap_or_default(),
        installed_at: install(KEY_INSTALLED_AT).and_then(|text| parse_instant(&text)),
        updated_at: install(KEY_UPDATED_AT).and_then(|text| parse_instant(&text)),
        installing: install(KEY_INSTALLING).filter(|text| !text.is_empty()),
        language: install(KEY_LANGUAGE).filter(|text| !text.is_empty()),
        look_for_updates: install(KEY_LOOK_FOR_UPDATES).and_then(|text| parse_bool(&text).ok()),
        modules_offered: install(KEY_MODULES_OFFERED).map(|text| tokens_in(&text)).unwrap_or_default(),
        programs,
    };
    (record, refused_names)
}
