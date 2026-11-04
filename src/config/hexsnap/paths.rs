//! Where Hexsnap's files live, apart from Hexway's and Hexpick's:
//! `settings.ini` under the roaming `%APPDATA%\Hexsnap`, its save points and
//! `state.ini` under `%LOCALAPPDATA%\Hexsnap`, which never roams. The file
//! names match Hexway's; only the product folder differs.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use crate::config::SettingsPaths;
use crate::config::paths::{SETTINGS_FILE_NAME, product_folder};

/// The folder name under `%APPDATA%` and `%LOCALAPPDATA%`.
pub(super) const HEXSNAP_FOLDER: &str = "Hexsnap";
const STATE_FILE_NAME: &str = "state.ini";

/// `%APPDATA%\Hexsnap\settings.ini`, with its save points in
/// `%LOCALAPPDATA%\Hexsnap\backups`. `None` when `%APPDATA%` is unset.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app reads Hexsnap's files yet"))]
pub fn hexsnap_settings_paths() -> Option<SettingsPaths> {
    Some(SettingsPaths {
        settings_file: product_folder("APPDATA", HEXSNAP_FOLDER)?.join(SETTINGS_FILE_NAME),
        backup_directory: product_folder("LOCALAPPDATA", HEXSNAP_FOLDER).map(|folder| folder.join("backups")),
    })
}

/// `%LOCALAPPDATA%\Hexsnap\state.ini`.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app reads Hexsnap's files yet"))]
pub fn hexsnap_state_path() -> Option<PathBuf> {
    Some(product_folder("LOCALAPPDATA", HEXSNAP_FOLDER)?.join(STATE_FILE_NAME))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{hexsnap_settings_paths, hexsnap_state_path};
    use crate::config::default_settings_paths;
    use std::path::PathBuf;

    #[test]
    fn hexsnap_s_files_sit_in_its_own_folders_never_in_another_product_s() {
        // Read only: the paths are resolved, never created or written.
        let folder = |variable: &str, product: &str| {
            PathBuf::from(std::env::var_os(variable).expect("set")).join(product)
        };
        let paths = hexsnap_settings_paths().expect("APPDATA is set");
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
