//! Hexsnap's own files, apart from Hexway's and Hexpick's: its `settings.ini`
//! (the capture shortcut, what Snip opens, whether captures are saved, and
//! where, and the recording options) and its `state.ini` (the kind, mode and
//! loupe used last). The same
//! reader, store operations and save sequence as Hexway's files, under
//! Hexsnap's header, in Hexsnap's folders, with a writer lock across
//! processes. Hexway's own key table never writes this file, and this one
//! never writes Hexway's or Hexpick's.

// Submodules.
mod keys;
mod paths;
mod save_folder;
mod state;
mod store;
mod tokens;

// -- Crate Imports --
use save_folder::{configured_folder, configured_record_folder};
use store::HexsnapStore;
use super::diagnostic::{FilePolicy, report_lines};
use super::settings::{SettingsPaths, StoreSource, read_settings_bytes};

/// How reports name the file, apart from Hexway's own `settings.ini`.
const REPORTED_FILE_NAME: &str = r"Hexsnap\settings.ini";

/// Load Hexsnap's `settings.ini` and the bytes it was read from, the
/// baseline of its first save. Nothing is written: a missing file stays
/// missing until the first change, and a file that could not be read is
/// never saved over. A save folder that is refused is said once, and
/// captures go to the Screenshots folder until it is changed; a recordings
/// folder that is refused likewise, and recordings go to Videos.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app reads Hexsnap's file yet"))]
pub fn load_hexsnap_settings(paths: Option<&SettingsPaths>) -> (HexsnapStore, Option<Vec<u8>>) {
    let Some(paths) = paths else {
        eprintln!("hexway: %APPDATA% is unset; Hexsnap's settings are not read or saved");
        return (HexsnapStore::empty(StoreSource::Unavailable), None);
    };
    let failed_to_load = |reason: &dyn std::fmt::Display| {
        eprintln!("hexway: could not read {REPORTED_FILE_NAME}: {reason}; using Hexsnap's defaults");
        (HexsnapStore::empty(StoreSource::FailedToLoad), None)
    };
    let bytes = match read_settings_bytes(&paths.settings_file) {
        Ok(bytes) => bytes,
        Err(error) => return failed_to_load(&error),
    };
    let mut diagnostics = Vec::new();
    match HexsnapStore::from_bytes(bytes.as_deref(), &mut diagnostics) {
        Ok(store) => {
            for line in report_lines(REPORTED_FILE_NAME, FilePolicy::SettingsFile, diagnostics) {
                eprintln!("{line}");
            }
            if let Err(refusal) = configured_folder(store.settings()) {
                eprintln!("hexway: the folder in {REPORTED_FILE_NAME} is not used: {refusal}");
            }
            if let Err(refusal) = configured_record_folder(store.settings()) {
                eprintln!("hexway: the recordings folder in {REPORTED_FILE_NAME} is not used: {refusal}");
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
    use super::load_hexsnap_settings;
    use crate::config::scratch::ScratchDirectory;
    use crate::config::settings::{SettingsPaths, StoreSource};

    fn paths(scratch: &ScratchDirectory) -> SettingsPaths {
        SettingsPaths {
            settings_file: scratch.path.join("Roaming").join("Hexsnap").join("settings.ini"),
            backup_directory: Some(scratch.path.join("Local").join("Hexsnap").join("backups")),
        }
    }

    #[test]
    fn loading_reads_the_file_and_writes_nothing() {
        let scratch = ScratchDirectory::new("hexsnap_load");
        let paths = paths(&scratch);
        let (store, bytes) = load_hexsnap_settings(Some(&paths));
        assert_eq!((store.source(), bytes), (StoreSource::Absent, None));
        assert!(!paths.settings_file.parent().unwrap().exists(), "no folder is created");
        assert!(!paths.backup_directory.as_ref().unwrap().exists());

        std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
        let text = b"[hexsnap]\r\nschema = 1\r\n[capture]\r\nsave = false\r\n";
        std::fs::write(&paths.settings_file, text).unwrap();
        let (store, bytes) = load_hexsnap_settings(Some(&paths));
        assert_eq!(store.source(), StoreSource::Loaded);
        assert!(!store.settings().capture.save);
        assert_eq!(bytes.as_deref(), Some(&text[..]));

        std::fs::write(&paths.settings_file, [0xFF, 0xFE, 0x00, 0x00]).unwrap();
        assert_eq!(load_hexsnap_settings(Some(&paths)).0.source(), StoreSource::FailedToLoad);
        assert_eq!(load_hexsnap_settings(None).0.source(), StoreSource::Unavailable);
    }
}
