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
use save_folder::configured_record_folder;
use store::HexsnapStore;
use super::diagnostic::{FilePolicy, report_lines};
use super::settings::{SettingsPaths, StoreSource, read_settings_bytes};

// Re-exported for the Print Screen switch, the capture overlay and the
// tables' tests.
pub use keys::{HexsnapKey, HexsnapSettings};
pub use paths::{hexsnap_settings_paths, hexsnap_state_path};
pub use save_folder::{configured_folder, picked_folder};
pub use state::{SnapState, StateChange, load_state, save_state};
pub use tokens::{CaptureKind, CaptureMode, SnipOpens};

/// How reports name the file, apart from Hexway's own `settings.ini`.
const REPORTED_FILE_NAME: &str = r"Hexsnap\settings.ini";

/// Whether the Print Screen switch is on in Hexsnap's `settings.ini` at
/// `paths`, read and never written: off where the file is absent or cannot
/// be read. With `say_faults`, each value that does not read is said as a
/// load says it, so a file read again says nothing twice; the folders are
/// checked where captures are saved, not here.
pub fn read_print_screen_switch(paths: Option<&SettingsPaths>, say_faults: bool) -> bool {
    read_hexsnap_settings(paths, say_faults).capture.print_screen
}

/// Hexsnap's settings in its `settings.ini` at `paths`, read and never
/// written: the defaults where the file is absent or cannot be read. With
/// `say_faults`, each value that does not read is said as a load says it.
pub fn read_hexsnap_settings(paths: Option<&SettingsPaths>, say_faults: bool) -> HexsnapSettings {
    let Some(bytes) = paths.and_then(|paths| read_settings_bytes(&paths.settings_file).ok().flatten()) else {
        return HexsnapSettings::default();
    };
    let mut diagnostics = Vec::new();
    let Ok(store) = HexsnapStore::from_bytes(Some(&bytes), &mut diagnostics) else {
        return HexsnapSettings::default();
    };
    if say_faults {
        for line in report_lines(REPORTED_FILE_NAME, FilePolicy::SettingsFile, diagnostics) {
            eprintln!("{line}");
        }
    }
    store.settings().clone()
}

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
    use super::{load_hexsnap_settings, read_print_screen_switch};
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

    #[test]
    fn the_print_screen_switch_is_off_until_the_file_turns_it_on_and_reading_writes_nothing() {
        let scratch = ScratchDirectory::new("hexsnap_print_screen");
        let paths = paths(&scratch);
        assert!(!read_print_screen_switch(Some(&paths), true), "no file");
        assert!(!read_print_screen_switch(None, true), "no %APPDATA%");
        assert!(!paths.settings_file.parent().unwrap().exists(), "no folder is created");

        std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
        let on = b"[hexsnap]\r\nschema = 1\r\n[capture]\r\nprint_screen = true\r\n";
        std::fs::write(&paths.settings_file, on).unwrap();
        assert!(read_print_screen_switch(Some(&paths), true));
        assert_eq!(std::fs::read(&paths.settings_file).unwrap(), on, "read, never written");

        std::fs::write(&paths.settings_file, b"[hexsnap]\r\nschema = 1\r\n[capture]\r\nprint_screen = maybe\r\n").unwrap();
        assert!(!read_print_screen_switch(Some(&paths), true), "a value that does not read is off");
        std::fs::write(&paths.settings_file, [0xFF, 0xFE, 0x00, 0x00]).unwrap();
        assert!(!read_print_screen_switch(Some(&paths), true), "a file that cannot be read is off");
    }
}
