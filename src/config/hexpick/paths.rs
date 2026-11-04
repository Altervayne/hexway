//! Where Hexpick's files live, apart from Hexway's: `settings.ini` under the
//! roaming `%APPDATA%\Hexpick`, its save points and the pick history under
//! `%LOCALAPPDATA%\Hexpick`, which never roams. The file names match
//! Hexway's; only the product folder differs.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use crate::config::SettingsPaths;
use crate::config::paths::{SETTINGS_FILE_NAME, product_folder};

/// The folder name under `%APPDATA%` and `%LOCALAPPDATA%`.
const HEXPICK_FOLDER: &str = "Hexpick";
#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app reads the pick history yet"))]
const HISTORY_FILE_NAME: &str = "history.ini";

/// `%APPDATA%\Hexpick\settings.ini`, with its save points in
/// `%LOCALAPPDATA%\Hexpick\backups`. `None` when `%APPDATA%` is unset.
pub fn hexpick_settings_paths() -> Option<SettingsPaths> {
    Some(SettingsPaths {
        settings_file: product_folder("APPDATA", HEXPICK_FOLDER)?.join(SETTINGS_FILE_NAME),
        backup_directory: product_folder("LOCALAPPDATA", HEXPICK_FOLDER).map(|folder| folder.join("backups")),
    })
}

/// `%LOCALAPPDATA%\Hexpick\history.ini`.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app reads the pick history yet"))]
pub fn hexpick_history_path() -> Option<PathBuf> {
    Some(product_folder("LOCALAPPDATA", HEXPICK_FOLDER)?.join(HISTORY_FILE_NAME))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{hexpick_history_path, hexpick_settings_paths};
    use crate::config::default_settings_paths;
    use std::path::PathBuf;

    #[test]
    fn hexpick_s_files_sit_in_its_own_folders_never_in_hexway_s() {
        // Read only: the paths are resolved, never created or written.
        let folder = |variable: &str| PathBuf::from(std::env::var_os(variable).expect("set")).join("Hexpick");
        let paths = hexpick_settings_paths().expect("APPDATA is set");
        assert_eq!(paths.settings_file, folder("APPDATA").join("settings.ini"));
        assert_eq!(paths.backup_directory, Some(folder("LOCALAPPDATA").join("backups")));
        assert_eq!(hexpick_history_path(), Some(folder("LOCALAPPDATA").join("history.ini")));
        let hexway = default_settings_paths().expect("APPDATA is set");
        assert_ne!(paths.settings_file, hexway.settings_file);
        assert_ne!(paths.backup_directory, hexway.backup_directory);
    }
}
