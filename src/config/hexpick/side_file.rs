//! The side modules' own `settings.ini` files (Hexpick's, Hexspan's,
//! Hexsnap's and Hexboard's), one per module: the section
//! that heads each, the folder it sits in under `%APPDATA%`, with its save
//! points under `%LOCALAPPDATA%`, and the name reports give it. One store,
//! one reader and one save sequence serve every file on the list; a file is
//! saved only under its own header.

// -- Crate Imports --
use super::keys::SECTION_RULER;
use crate::config::SettingsPaths;
use crate::config::hexboard::{is_exclusion_record, is_hexboard_key};
use crate::config::hexsnap::is_hexsnap_key;
use crate::config::paths::{SETTINGS_FILE_NAME, product_folder};
use crate::config::settings::StoreOperation;

/// One side module's settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SideFile {
    /// The section that heads the file: `hexpick`.
    pub header: &'static str,
    /// Its folder under `%APPDATA%` and `%LOCALAPPDATA%`: `Hexpick`.
    pub folder: &'static str,
    /// How reports and the error stream name it.
    pub reported: &'static str,
}

/// Hexpick's file: the picker's keys and the favourites.
pub const HEXPICK_FILE: SideFile = SideFile { header: "hexpick", folder: "Hexpick", reported: r"Hexpick\settings.ini" };

/// Hexspan's file: the ruler's keys.
pub const HEXSPAN_FILE: SideFile = SideFile { header: "hexspan", folder: "Hexspan", reported: r"Hexspan\settings.ini" };

/// Hexsnap's file: the capture and recording keys.
pub const HEXSNAP_FILE: SideFile = SideFile { header: "hexsnap", folder: "Hexsnap", reported: r"Hexsnap\settings.ini" };

/// Hexboard's file: the clipboard history's keys and exclusions.
pub const HEXBOARD_FILE: SideFile = SideFile { header: "hexboard", folder: "Hexboard", reported: r"Hexboard\settings.ini" };

/// Every side file the settings window saves, in the order the settings window keeps them.
pub const SIDE_FILES: [SideFile; 4] = [HEXPICK_FILE, HEXSPAN_FILE, HEXSNAP_FILE, HEXBOARD_FILE];

/// The side file `operation` goes to: Hexspan's for a ruler key, Hexsnap's
/// for a capture, save or record key, Hexboard's for its keys and exclusion
/// records, Hexpick's for everything else, the picker's keys and the
/// favourites' records.
fn file_of_operation(operation: &StoreOperation) -> SideFile {
    match operation {
        StoreOperation::SetKey { section, key, .. } | StoreOperation::RemoveKey { section, key } => {
            if section.eq_ignore_ascii_case(SECTION_RULER) {
                HEXSPAN_FILE
            } else if is_hexsnap_key(section, key) {
                HEXSNAP_FILE
            } else if is_hexboard_key(section, key) {
                HEXBOARD_FILE
            } else {
                HEXPICK_FILE
            }
        }
        StoreOperation::InsertRecord { section, .. } | StoreOperation::RemoveRecord { section } => {
            if is_exclusion_record(section) { HEXBOARD_FILE } else { HEXPICK_FILE }
        }
    }
}

/// `operations` split by the side file each goes to, in the order of
/// `SIDE_FILES`, each part in the order given; a file none goes to is left
/// out. A change whose keys are in two files is never written wholly to one.
pub fn operations_by_file(operations: Vec<StoreOperation>) -> Vec<(SideFile, Vec<StoreOperation>)> {
    let mut parts: Vec<(SideFile, Vec<StoreOperation>)> = SIDE_FILES.iter().map(|file| (*file, Vec::new())).collect();
    for operation in operations {
        let file = file_of_operation(&operation);
        if let Some((_, part)) = parts.iter_mut().find(|(side, _)| *side == file) {
            part.push(operation);
        }
    }
    parts.retain(|(_, part)| !part.is_empty());
    parts
}

/// `%APPDATA%\<folder>\settings.ini`, with its save points in
/// `%LOCALAPPDATA%\<folder>\backups`. `None` when `%APPDATA%` is unset.
pub fn side_settings_paths(file: SideFile) -> Option<SettingsPaths> {
    Some(SettingsPaths {
        settings_file: product_folder("APPDATA", file.folder)?.join(SETTINGS_FILE_NAME),
        backup_directory: product_folder("LOCALAPPDATA", file.folder).map(|folder| folder.join("backups")),
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HEXBOARD_FILE, HEXPICK_FILE, HEXSNAP_FILE, HEXSPAN_FILE, SIDE_FILES, is_hexsnap_key, operations_by_file, side_settings_paths};
    use crate::config::hexboard::{HexboardKey, exclusion_operations};
    use crate::config::hexpick::keys::HexpickKey;
    use crate::config::hexsnap::HexsnapKey;
    use crate::config::settings::StoreOperation;
    use std::path::PathBuf;

    #[test]
    fn the_ruler_s_keys_go_to_hexspan_s_file_and_the_rest_to_hexpick_s() {
        for key in [HexpickKey::RulerMode, HexpickKey::RulerUnit, HexpickKey::Snap, HexpickKey::RulerHotkey] {
            assert_eq!(operations_by_file(vec![key.operation("x")]), [(HEXSPAN_FILE, vec![key.operation("x")])]);
            assert_eq!(operations_by_file(vec![key.removal()]), [(HEXSPAN_FILE, vec![key.removal()])], "{key:?}");
        }
        for key in [HexpickKey::CopyFormat, HexpickKey::Zoom, HexpickKey::PickerHotkey, HexpickKey::HistorySize] {
            assert_eq!(operations_by_file(vec![key.operation("x")]), [(HEXPICK_FILE, vec![key.operation("x")])]);
        }
        let star = StoreOperation::RemoveRecord { section: "palette.f".to_owned() };
        assert_eq!(operations_by_file(vec![star.clone()]), [(HEXPICK_FILE, vec![star])], "a favourite");
        assert!(operations_by_file(Vec::new()).is_empty(), "no change: no file");
    }

    #[test]
    fn every_hexsnap_key_goes_to_hexsnap_s_file_and_nothing_else_does() {
        let keys = [
            HexsnapKey::Hotkey,
            HexsnapKey::SnipOpens,
            HexsnapKey::Save,
            HexsnapKey::PrintScreen,
            HexsnapKey::FindControls,
            HexsnapKey::Snap,
            HexsnapKey::After,
            HexsnapKey::SaveFolder,
            HexsnapKey::Countdown,
            HexsnapKey::Microphone,
            HexsnapKey::SystemSound,
            HexsnapKey::Pointer,
            HexsnapKey::Clicks,
            HexsnapKey::RecordFolder,
            HexsnapKey::KeepText,
        ];
        for key in keys {
            assert_eq!(operations_by_file(vec![key.operation("x")]), [(HEXSNAP_FILE, vec![key.operation("x")])], "{key:?}");
            assert_eq!(operations_by_file(vec![key.removal()]), [(HEXSNAP_FILE, vec![key.removal()])], "{key:?}");
        }
        let shared = StoreOperation::SetKey { section: "history".to_owned(), key: "hotkey".to_owned(), value: "x".to_owned() };
        assert!(!is_hexsnap_key("history", "hotkey") && is_hexsnap_key("HISTORY", "KEEP_TEXT"), "the shared section splits by key");
        assert!(operations_by_file(vec![shared]).iter().all(|(file, _)| *file != HEXSNAP_FILE), "Hexway's [history] hotkey never goes to Hexsnap's file");
        let (zoom, unit, save) = (HexpickKey::Zoom.operation("12"), HexpickKey::RulerUnit.operation("dip"), HexsnapKey::Save.operation("false"));
        let parts = operations_by_file(vec![save.clone(), unit.clone(), zoom.clone()]);
        assert_eq!(parts, [(HEXPICK_FILE, vec![zoom]), (HEXSPAN_FILE, vec![unit]), (HEXSNAP_FILE, vec![save])], "three files, one part each");
    }

    #[test]
    fn hexboard_s_keys_and_exclusions_go_to_its_file_and_no_other_key_or_record_does() {
        let exclusion = exclusion_operations(&[], "keys.exe", None).unwrap().remove(0);
        let gone = StoreOperation::RemoveRecord { section: "EXCLUDE.a".to_owned() };
        for operation in [exclusion.clone(), gone] {
            assert_eq!(operations_by_file(vec![operation.clone()]), [(HEXBOARD_FILE, vec![operation])]);
        }
        let keys = [
            HexboardKey::Capture,
            HexboardKey::Answered,
            HexboardKey::MaxItems,
            HexboardKey::MaxAgeDays,
            HexboardKey::MaxTotalMb,
            HexboardKey::MaxItemMb,
            HexboardKey::KeepRich,
            HexboardKey::KeepImages,
            HexboardKey::KeepFiles,
            HexboardKey::BuiltinExclusions,
            HexboardKey::HidePreviews,
            HexboardKey::ClipboardHistory,
            HexboardKey::Hotkey,
            HexboardKey::WinV,
        ];
        for key in keys {
            for operation in [key.operation("x"), key.removal()] {
                assert_eq!(operations_by_file(vec![operation.clone()]), [(HEXBOARD_FILE, vec![operation])], "{key:?}");
            }
        }
        let (zoom, unit) = (HexpickKey::Zoom.operation("12"), HexpickKey::RulerUnit.operation("dip"));
        let (save, capture) = (HexsnapKey::Save.operation("false"), HexboardKey::Capture.operation("true"));
        let parts = operations_by_file(vec![capture.clone(), save.clone(), unit.clone(), zoom.clone()]);
        let expected = [(HEXPICK_FILE, vec![zoom]), (HEXSPAN_FILE, vec![unit]), (HEXSNAP_FILE, vec![save]), (HEXBOARD_FILE, vec![capture])];
        assert_eq!(parts, expected, "split four ways");
        let history = HexpickKey::HistorySize.operation("5");
        assert_eq!(operations_by_file(vec![history.clone()]), [(HEXPICK_FILE, vec![history])]);
    }

    #[test]
    fn a_change_of_both_files_keys_is_split_never_written_wholly_to_one() {
        let (zoom, unit) = (HexpickKey::Zoom.operation("12"), HexpickKey::RulerUnit.operation("dip"));
        let (format, mode) = (HexpickKey::CopyFormat.operation("hsl"), HexpickKey::RulerMode.operation("box"));
        let parts = operations_by_file(vec![unit.clone(), zoom.clone(), mode.clone(), format.clone()]);
        assert_eq!(parts, [(HEXPICK_FILE, vec![zoom, format]), (HEXSPAN_FILE, vec![unit, mode])], "each in its order");
    }

    #[test]
    fn each_side_file_sits_in_its_own_folders_under_its_own_header() {
        // Read only: the paths are resolved, never created or written.
        let folder = |variable: &str, name: &str| PathBuf::from(std::env::var_os(variable).expect("set")).join(name);
        let hexspan = side_settings_paths(HEXSPAN_FILE).expect("APPDATA is set");
        assert_eq!(hexspan.settings_file, folder("APPDATA", "Hexspan").join("settings.ini"));
        assert_eq!(hexspan.backup_directory, Some(folder("LOCALAPPDATA", "Hexspan").join("backups")));
        let hexpick = side_settings_paths(HEXPICK_FILE).expect("APPDATA is set");
        assert_eq!(hexpick.settings_file, folder("APPDATA", "Hexpick").join("settings.ini"));
        for (index, file) in SIDE_FILES.iter().enumerate() {
            for other in &SIDE_FILES[index + 1..] {
                assert!(file.header != other.header && file.folder != other.folder);
            }
            assert!(file.header != "hexway", "never Hexway's header");
        }
    }
}
