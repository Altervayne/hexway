//! Where Hexpick's pick history lives, apart from Hexway's files: under
//! `%LOCALAPPDATA%\Hexpick`, which never roams, beside its settings' save
//! points. Each side file's own `settings.ini` is placed by `side_file`.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::side_file::HEXPICK_FILE;
use crate::config::paths::product_folder;

const HISTORY_FILE_NAME: &str = "history.ini";

/// `%LOCALAPPDATA%\Hexpick\history.ini`.
pub fn hexpick_history_path() -> Option<PathBuf> {
    Some(product_folder("LOCALAPPDATA", HEXPICK_FILE.folder)?.join(HISTORY_FILE_NAME))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::hexpick_history_path;
    use crate::config::default_settings_paths;
    use crate::config::hexpick::side_file::{HEXPICK_FILE, side_settings_paths};
    use std::path::PathBuf;

    #[test]
    fn hexpick_s_files_sit_in_its_own_folders_never_in_hexway_s() {
        // Read only: the paths are resolved, never created or written.
        let folder = |variable: &str| PathBuf::from(std::env::var_os(variable).expect("set")).join("Hexpick");
        let paths = side_settings_paths(HEXPICK_FILE).expect("APPDATA is set");
        assert_eq!(paths.settings_file, folder("APPDATA").join("settings.ini"));
        assert_eq!(paths.backup_directory, Some(folder("LOCALAPPDATA").join("backups")));
        assert_eq!(hexpick_history_path(), Some(folder("LOCALAPPDATA").join("history.ini")));
        let hexway = default_settings_paths().expect("APPDATA is set");
        assert_ne!(paths.settings_file, hexway.settings_file);
        assert_ne!(paths.backup_directory, hexway.backup_directory);
    }
}
