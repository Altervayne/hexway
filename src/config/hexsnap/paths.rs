//! Where Hexsnap's state file lives: `state.ini` under the
//! `%LOCALAPPDATA%\Hexsnap`, which never roams. Its `settings.ini` and save
//! points are placed with the other side files (`hexpick::side_file`).

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use crate::config::paths::product_folder;

/// The folder name under `%LOCALAPPDATA%`.
const HEXSNAP_FOLDER: &str = "Hexsnap";
const STATE_FILE_NAME: &str = "state.ini";

/// `%LOCALAPPDATA%\Hexsnap\state.ini`.
pub fn hexsnap_state_path() -> Option<PathBuf> {
    Some(product_folder("LOCALAPPDATA", HEXSNAP_FOLDER)?.join(STATE_FILE_NAME))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::hexsnap_state_path;
    use crate::config::{HEXSNAP_FILE, default_settings_paths, side_settings_paths};
    use std::path::PathBuf;

    #[test]
    fn hexsnap_s_files_sit_in_its_own_folders_never_in_another_product_s() {
        // Read only: the paths are resolved, never created or written.
        let folder = |variable: &str, product: &str| {
            PathBuf::from(std::env::var_os(variable).expect("set")).join(product)
        };
        let paths = side_settings_paths(HEXSNAP_FILE).expect("APPDATA is set");
        assert_eq!(paths.settings_file, folder("APPDATA", "Hexsnap").join("settings.ini"));
        assert_eq!(paths.backup_directory, Some(folder("LOCALAPPDATA", "Hexsnap").join("backups")));
        assert_eq!(hexsnap_state_path(), Some(folder("LOCALAPPDATA", "Hexsnap").join("state.ini")));
        let hexway = default_settings_paths().expect("APPDATA is set");
        assert_ne!(paths.settings_file, hexway.settings_file);
        assert_ne!(paths.backup_directory, hexway.backup_directory);
        assert!(!paths.settings_file.starts_with(folder("APPDATA", "Hexpick")));
        assert!(!paths.settings_file.starts_with(folder("APPDATA", "Hexway")));
    }
}
