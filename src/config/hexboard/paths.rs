//! Where Hexboard's local files live, under `%LOCALAPPDATA%\Hexboard`, which
//! never roams: `state.ini` and the `store` folder. Its `settings.ini` and
//! save points are placed with the other side files (`hexpick::side_file`).

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use crate::config::hexpick::HEXBOARD_FILE;
use crate::config::paths::product_folder;

const STATE_FILE_NAME: &str = "state.ini";
const STORE_FOLDER_NAME: &str = "store";

/// `%LOCALAPPDATA%\Hexboard\state.ini`.
pub fn hexboard_state_path() -> Option<PathBuf> {
    Some(product_folder("LOCALAPPDATA", HEXBOARD_FILE.folder)?.join(STATE_FILE_NAME))
}

/// `%LOCALAPPDATA%\Hexboard\store`.
pub fn hexboard_store_path() -> Option<PathBuf> {
    Some(product_folder("LOCALAPPDATA", HEXBOARD_FILE.folder)?.join(STORE_FOLDER_NAME))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{hexboard_state_path, hexboard_store_path};
    use crate::config::{HEXBOARD_FILE, default_settings_paths, side_settings_paths};
    use std::path::PathBuf;

    #[test]
    fn hexboard_s_files_sit_in_its_own_folders_never_in_another_product_s() {
        // Read only: the paths are resolved, never created or written.
        let folder = |variable: &str| PathBuf::from(std::env::var_os(variable).expect("set")).join("Hexboard");
        let paths = side_settings_paths(HEXBOARD_FILE).expect("APPDATA is set");
        assert_eq!(paths.settings_file, folder("APPDATA").join("settings.ini"));
        assert_eq!(paths.backup_directory, Some(folder("LOCALAPPDATA").join("backups")));
        assert_eq!(hexboard_state_path(), Some(folder("LOCALAPPDATA").join("state.ini")));
        assert_eq!(hexboard_store_path(), Some(folder("LOCALAPPDATA").join("store")));
        let hexway = default_settings_paths().expect("APPDATA is set");
        assert_ne!(paths.settings_file, hexway.settings_file);
        assert_ne!(paths.backup_directory, hexway.backup_directory);
    }
}
