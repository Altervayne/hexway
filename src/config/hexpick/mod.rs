//! The side modules' own files, apart from Hexway's: Hexpick's
//! `settings.ini` (the picker's keys and the favourites' palettes) and its
//! pick history, Hexspan's `settings.ini` (the ruler's keys) and Hexsnap's
//! (the capture and recording keys, whose table is `config::hexsnap`) and
//! Hexboard's (the clipboard history's, `config::hexboard`). The same
//! reader, store operations and save sequence as Hexway's files, each under
//! its own header in its own folders (`side_file`), with a writer lock
//! across processes. Hexway's own key table never writes these files, and
//! theirs never writes Hexway's. The ruler's keys once lived in Hexpick's
//! file: they are copied into Hexspan's once (`ruler_copy`).

// Submodules.
mod colour_book;
mod favourites;
mod history;
mod keys;
mod paths;
mod picked;
mod refused;
mod ruler_copy;
mod save;
mod session;
mod side_file;
mod store;
mod tokens;

pub use colour_book::ColourBook;
pub use favourites::{Palette, favourite_operations};
pub use history::{HistoryChange, HistoryNotSaved, save_history};
pub use keys::{HexpickKey, HexpickSettings};
pub use paths::hexpick_history_path;
pub use ruler_copy::{RulerCopy, copy_ruler_once};
pub use save::{HexpickSave, save_hexpick_snapshot};
pub use session::{HexpickDisk, HexpickSession};
pub use refused::HexpickRefused;
pub use side_file::{
    HEXBOARD_FILE, HEXPICK_FILE, HEXSNAP_FILE, HEXSPAN_FILE, SIDE_FILES, SideFile, operations_by_file,
    side_settings_paths,
};
pub use tokens::{CopyFormat, RulerMode, RulerUnit};

// -- Crate Imports --
use store::HexpickStore;
use super::diagnostic::{FilePolicy, report_lines};
use super::hexsnap::report_unusable_folders;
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
            if file == HEXSNAP_FILE {
                report_unusable_folders(store.snap_settings(), file.reported);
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
    use super::{
        CopyFormat, HEXPICK_FILE, HEXSNAP_FILE, HexpickSettings, RulerMode, RulerUnit, load_side_settings, read_side_settings,
    };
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
    fn hexsnap_s_file_loads_as_the_others_do_and_a_refused_folder_changes_nothing_in_it() {
        let scratch = ScratchDirectory::new("hexsnap_load");
        let paths = paths(&scratch, "Hexsnap");
        let (store, bytes) = load_side_settings(HEXSNAP_FILE, Some(&paths));
        assert_eq!((store.source(), bytes), (StoreSource::Absent, None));
        assert_eq!(store.snap_settings(), &crate::config::HexsnapSettings::default());
        assert!(!paths.settings_file.parent().unwrap().exists(), "no folder is created");

        std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
        let text = b"[hexsnap]\r\nschema = 1\r\n[capture]\r\nsave = false\r\nprint_screen = true\r\n[save]\r\nfolder = relative\r\n";
        std::fs::write(&paths.settings_file, text).unwrap();
        let (store, bytes) = load_side_settings(HEXSNAP_FILE, Some(&paths));
        let snap = store.snap_settings();
        assert!(!snap.capture.save && snap.capture.print_screen);
        assert_eq!(snap.save_folder.as_deref(), Some("relative"), "kept as written, said once and not used");
        assert_eq!(bytes.as_deref(), Some(&text[..]));
        assert_eq!(std::fs::read(&paths.settings_file).unwrap(), text, "read, never written");
        std::fs::write(&paths.settings_file, [0xFF, 0xFE, 0x00, 0x00]).unwrap();
        assert_eq!(load_side_settings(HEXSNAP_FILE, Some(&paths)).0.source(), StoreSource::FailedToLoad);
    }

    /// A file written by hand: LF line ends, no BOM, a comment, a shortcut
    /// Hexsnap refuses. The house format is CRLF, so a save writes every line
    /// back with CRLF; each line and the comment survive.
    #[test]
    fn a_hand_written_hexsnap_file_loads_as_hexsnap_s_and_a_commit_keeps_every_line() {
        use super::session::HexpickSession;
        use crate::config::settings::StoreOperation;
        let text = "; my snaps\n[hexsnap]\nschema = 1\n[capture]\nprint_screen = true\nhotkey = ctrl+alt+s\n";
        let mut diagnostics = Vec::new();
        let store = super::store::HexpickStore::from_bytes(HEXSNAP_FILE, Some(text.as_bytes()), &mut diagnostics).unwrap();
        assert!(store.snap_settings().capture.print_screen, "the switch is on");
        assert_eq!(store.snap_settings().capture.hotkey, crate::config::HotkeySetting::Off, "the shortcut is refused");
        assert_eq!(diagnostics.len(), 1, "one diagnostic: {diagnostics:?}");
        assert!(store.save_refusal().is_none(), "it is Hexsnap's own file");

        let mut session = HexpickSession::new(store, Some(text.as_bytes().to_vec()));
        let operation = StoreOperation::SetKey { section: "capture".to_owned(), key: "save".to_owned(), value: "false".to_owned() };
        let snapshot = session.commit(&[operation]).unwrap().snapshot.expect("a snapshot");
        let written = String::from_utf8(snapshot.bytes).unwrap();
        assert!(!written.contains("\r\n\r\n") && written.ends_with("\r\n") && !written.replace("\r\n", "").contains('\n'), "CRLF throughout");
        let lines: Vec<&str> = written.split("\r\n").filter(|line| !line.is_empty()).collect();
        for original in text.lines() {
            assert!(lines.contains(&original), "{original:?} survives: {lines:?}");
        }
        assert!(lines.contains(&"save = false"), "{lines:?}");
        assert_eq!(lines.len(), text.lines().count() + 1, "one line added, none lost");
        assert!(session.snap_settings().capture.print_screen && !session.snap_settings().capture.save);
    }

    /// The remembered snapping mode of each tool, written through the store as
    /// the bar's button writes it and read again from the bytes saved.
    #[test]
    fn each_tool_s_snapping_mode_round_trips_through_its_own_file() {
        use super::session::HexpickSession;
        use super::store::HexpickStore;
        use crate::config::{HEXSPAN_FILE, HexpickKey, HexsnapKey};
        let flip = |file: super::SideFile, header: &str, operation, on: bool| -> HexpickStore {
            let text = format!("[{header}]\r\nschema = 1\r\n");
            let mut diagnostics = Vec::new();
            let store = HexpickStore::from_bytes(file, Some(text.as_bytes()), &mut diagnostics).unwrap();
            let mut session = HexpickSession::new(store, Some(text.into_bytes()));
            let saved = session.commit(&[operation]).unwrap().snapshot.expect("a snapshot");
            let written = String::from_utf8(saved.bytes.clone()).unwrap();
            assert!(written.contains(&format!("snap = {on}")), "{written}");
            HexpickStore::from_bytes(file, Some(&saved.bytes), &mut diagnostics).unwrap()
        };
        let snap = flip(HEXSNAP_FILE, "hexsnap", HexsnapKey::Snap.operation("false"), false);
        assert!(!snap.snap_settings().capture.snap, "Hexsnap reads back what the button wrote");
        assert!(crate::config::HexsnapSettings::default().capture.snap, "absent reads on");
        let span = flip(HEXSPAN_FILE, "hexspan", HexpickKey::Snap.operation("false"), false);
        assert!(!span.settings().ruler.snap, "Hexspan reads back what the button wrote");
        let again = flip(HEXSPAN_FILE, "hexspan", HexpickKey::Snap.operation("true"), true);
        assert!(again.settings().ruler.snap, "and turned on again");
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
