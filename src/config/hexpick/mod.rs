//! Hexpick's own files, apart from Hexway's: its `settings.ini` (the
//! picker's and the ruler's keys, and the favourites' palettes) and its pick
//! history. The same reader, store operations and save sequence as Hexway's
//! files, under Hexpick's header, in Hexpick's folders, with a writer lock
//! across processes. Hexway's own key table never writes this file, and this
//! one never writes Hexway's.

#![cfg_attr(not(test), expect(dead_code, reason = "nothing in the app reads or writes Hexpick's files yet"))]

// Submodules.
mod favourites;
mod history;
mod keys;
mod paths;
mod store;
mod tokens;

// -- Crate Imports --
use store::HexpickStore;
use super::diagnostic::{FilePolicy, report_lines};
use super::settings::{SettingsPaths, StoreSource, read_settings_bytes};

/// How reports name the file, apart from Hexway's own `settings.ini`.
const REPORTED_FILE_NAME: &str = r"Hexpick\settings.ini";

/// Load Hexpick's `settings.ini` and the bytes it was read from, the
/// baseline of its first save. Nothing is written: a missing file stays
/// missing until the first change, and a file that could not be read is
/// never saved over.
pub fn load_hexpick_settings(paths: Option<&SettingsPaths>) -> (HexpickStore, Option<Vec<u8>>) {
    let Some(paths) = paths else {
        eprintln!("hexway: %APPDATA% is unset; Hexpick's settings are not read or saved");
        return (HexpickStore::empty(StoreSource::Unavailable), None);
    };
    let failed_to_load = |reason: &dyn std::fmt::Display| {
        eprintln!("hexway: could not read {REPORTED_FILE_NAME}: {reason}; using Hexpick's defaults");
        (HexpickStore::empty(StoreSource::FailedToLoad), None)
    };
    let bytes = match read_settings_bytes(&paths.settings_file) {
        Ok(bytes) => bytes,
        Err(error) => return failed_to_load(&error),
    };
    let mut diagnostics = Vec::new();
    match HexpickStore::from_bytes(bytes.as_deref(), &mut diagnostics) {
        Ok(store) => {
            for line in report_lines(REPORTED_FILE_NAME, FilePolicy::SettingsFile, diagnostics) {
                eprintln!("{line}");
            }
            (store, bytes)
        }
        Err(undecodable) => failed_to_load(&undecodable),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::load_hexpick_settings;
    use crate::config::scratch::ScratchDirectory;
    use crate::config::settings::{SettingsPaths, StoreSource};

    fn paths(scratch: &ScratchDirectory) -> SettingsPaths {
        SettingsPaths {
            settings_file: scratch.path.join("Roaming").join("Hexpick").join("settings.ini"),
            backup_directory: Some(scratch.path.join("Local").join("Hexpick").join("backups")),
        }
    }

    #[test]
    fn loading_reads_the_file_and_writes_nothing() {
        let scratch = ScratchDirectory::new("hexpick_load");
        let paths = paths(&scratch);
        let (store, bytes) = load_hexpick_settings(Some(&paths));
        assert_eq!((store.source(), bytes), (StoreSource::Absent, None));
        assert!(!paths.settings_file.parent().unwrap().exists(), "no folder is created");
        assert!(!paths.backup_directory.as_ref().unwrap().exists());

        std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
        let text = b"[hexpick]\r\nschema = 1\r\n[picker]\r\nhistory_size = 12\r\n";
        std::fs::write(&paths.settings_file, text).unwrap();
        let (store, bytes) = load_hexpick_settings(Some(&paths));
        assert_eq!(store.source(), StoreSource::Loaded);
        assert_eq!(store.settings().picker.history_size, 12);
        assert_eq!(bytes.as_deref(), Some(&text[..]));

        std::fs::write(&paths.settings_file, [0xFF, 0xFE, 0x00, 0x00]).unwrap();
        assert_eq!(load_hexpick_settings(Some(&paths)).0.source(), StoreSource::FailedToLoad);
        assert_eq!(load_hexpick_settings(None).0.source(), StoreSource::Unavailable);
    }
}
