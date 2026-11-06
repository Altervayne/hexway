//! The side modules' own files, apart from Hexway's: Hexpick's
//! `settings.ini` (the picker's keys and the favourites' palettes) and its
//! pick history, and Hexspan's `settings.ini` (the ruler's keys). The same
//! reader, store operations and save sequence as Hexway's files, each under
//! its own header in its own folders (`side_file`), with a writer lock
//! across processes. Hexway's own key table never writes these files, and
//! theirs never writes Hexway's. The ruler's keys once lived in Hexpick's
//! file: they are copied into Hexspan's once (`ruler_copy`).

// Submodules.
mod favourites;
mod history;
mod keys;
mod paths;
mod ruler_copy;
mod save;
mod session;
mod side_file;
mod store;
mod tokens;

pub use favourites::{Palette, favourite_operations};
pub use history::{HistoryChange, HistoryNotSaved, PickHistory, load_history, save_history};
pub use keys::{HexpickKey, HexpickSettings};
pub use paths::hexpick_history_path;
pub use ruler_copy::{RulerCopy, copy_ruler_once};
pub use save::{HexpickSave, save_hexpick_snapshot};
pub use session::{HexpickDisk, HexpickSession};
pub use side_file::{HEXPICK_FILE, HEXSPAN_FILE, SIDE_FILES, SideFile, operations_by_file, side_settings_paths};
pub use store::HexpickRefused;
pub use tokens::{CopyFormat, RulerMode, RulerUnit};

// -- Crate Imports --
use store::HexpickStore;
use super::diagnostic::{FilePolicy, report_lines};
use super::settings::{SettingsPaths, StoreSource, read_settings_bytes};

/// Load the side `file`'s `settings.ini` and the bytes it was read from,
/// the baseline of its first save. Nothing is written: a missing file stays
/// missing until the first change, and a file that could not be read is
/// never saved over.
pub fn load_side_settings(file: SideFile, paths: Option<&SettingsPaths>) -> (HexpickStore, Option<Vec<u8>>) {
    let Some(paths) = paths else {
        eprintln!("hexway: %APPDATA% is unset; {} is not read or saved", file.reported);
        return (HexpickStore::empty(file, StoreSource::Unavailable), None);
    };
    let failed_to_load = |reason: &dyn std::fmt::Display| {
        eprintln!("hexway: could not read {}: {reason}; using its defaults", file.reported);
        (HexpickStore::empty(file, StoreSource::FailedToLoad), None)
    };
    let bytes = match read_settings_bytes(&paths.settings_file) {
        Ok(bytes) => bytes,
        Err(error) => return failed_to_load(&error),
    };
    let mut diagnostics = Vec::new();
    match HexpickStore::from_bytes(file, bytes.as_deref(), &mut diagnostics) {
        Ok(store) => {
            for line in report_lines(file.reported, FilePolicy::SettingsFile, diagnostics) {
                eprintln!("{line}");
            }
            (store, bytes)
        }
        Err(undecodable) => failed_to_load(&undecodable),
    }
}

/// The keys in the side `file`'s `settings.ini` at `paths`, read and never
/// written: the defaults where the file is absent or cannot be read, and
/// each faulty value reported as a load reports it.
#[cfg(test)]
pub fn read_side_settings(file: SideFile, paths: Option<&SettingsPaths>) -> HexpickSettings {
    *load_side_settings(file, paths).0.settings()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CopyFormat, HEXPICK_FILE, HexpickSettings, RulerMode, RulerUnit, load_side_settings, read_side_settings};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{HotkeyChord, HotkeyKey, HotkeySetting};
    use crate::config::settings::{SettingsPaths, StoreSource};

    fn paths(scratch: &ScratchDirectory, folder: &str) -> SettingsPaths {
        SettingsPaths {
            settings_file: scratch.path.join("Roaming").join(folder).join("settings.ini"),
            backup_directory: Some(scratch.path.join("Local").join(folder).join("backups")),
        }
    }

    #[test]
    fn loading_reads_the_file_and_writes_nothing() {
        let scratch = ScratchDirectory::new("hexpick_load");
        let paths = paths(&scratch, "Hexpick");
        let (store, bytes) = load_side_settings(HEXPICK_FILE, Some(&paths));
        assert_eq!((store.source(), bytes), (StoreSource::Absent, None));
        assert!(!paths.settings_file.parent().unwrap().exists(), "no folder is created");
        assert!(!paths.backup_directory.as_ref().unwrap().exists());

        std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
        let text = b"[hexpick]\r\nschema = 1\r\n[picker]\r\nhistory_size = 12\r\n";
        std::fs::write(&paths.settings_file, text).unwrap();
        let (store, bytes) = load_side_settings(HEXPICK_FILE, Some(&paths));
        assert_eq!(store.source(), StoreSource::Loaded);
        assert_eq!(store.settings().picker.history_size, 12);
        assert_eq!(bytes.as_deref(), Some(&text[..]));

        std::fs::write(&paths.settings_file, [0xFF, 0xFE, 0x00, 0x00]).unwrap();
        assert_eq!(load_side_settings(HEXPICK_FILE, Some(&paths)).0.source(), StoreSource::FailedToLoad);
        assert_eq!(load_side_settings(HEXPICK_FILE, None).0.source(), StoreSource::Unavailable);
    }

    #[test]
    fn the_tools_read_their_keys_or_their_defaults_and_write_nothing() {
        let scratch = ScratchDirectory::new("hexpick_ruler");
        let paths = paths(&scratch, "Hexpick");
        let defaults = HexpickSettings::default();
        assert_eq!(read_side_settings(HEXPICK_FILE, Some(&paths)), defaults, "no file: the defaults");
        assert_eq!(read_side_settings(HEXPICK_FILE, None), defaults, "no folder to read");
        std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
        let text = "[hexpick]\nschema = 1\n[ruler]\nmode = box\nunit = dip\nsnap = off\nhotkey = alt+shift+m\n\
                    [picker]\ncopy_format = hsl\nzoom = 12\nsample_size = 3\nhotkey = ctrl+shift+p\n";
        std::fs::write(&paths.settings_file, text).unwrap();
        let read = read_side_settings(HEXPICK_FILE, Some(&paths));
        let ruler = read.ruler;
        assert_eq!((ruler.mode, ruler.unit, ruler.snap), (RulerMode::Box, RulerUnit::Dip, false));
        let chord = HotkeyChord { control: false, alt: true, shift: true, key: HotkeyKey::Letter(b'M') };
        assert_eq!(ruler.hotkey, HotkeySetting::Chord(chord));
        let picker = read.picker;
        assert_eq!((picker.copy_format, picker.zoom, picker.sample_size), (CopyFormat::Hsl, 12, 3));
        let chord = HotkeyChord { control: true, alt: false, shift: true, key: HotkeyKey::Letter(b'P') };
        assert_eq!(picker.hotkey, HotkeySetting::Chord(chord));
        assert_eq!(std::fs::read_to_string(&paths.settings_file).unwrap(), text, "read, never written");
        std::fs::write(&paths.settings_file, [0xFF, 0xFE, 0x00, 0x00]).unwrap();
        assert_eq!(read_side_settings(HEXPICK_FILE, Some(&paths)), defaults, "unreadable: the defaults");
    }
}
