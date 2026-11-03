//! Where Hexway's files live: `config.ini` and `settings.ini` under the
//! roaming `%APPDATA%\Hexway`, save points under `%LOCALAPPDATA%\Hexway`,
//! which never roams. Read from the environment, so `config` stays free of
//! any FFI.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::SettingsPaths;

pub(super) const CONFIG_FILE_NAME: &str = "config.ini";
pub(super) const SETTINGS_FILE_NAME: &str = "settings.ini";

/// The roaming per-user config path, `%APPDATA%\Hexway\config.ini`.
///
/// `%APPDATA%` (Roaming) is the conventional store for hand-editable per-user
/// application config on Windows, and reading it from the environment keeps
/// `config` free of any FFI or `windows` dependency. An interactive desktop
/// session always sets it; if it is somehow absent there is no path to resolve
/// and the caller has nothing to load, so it falls back to defaults.
pub fn default_config_path() -> Option<PathBuf> {
    Some(hexway_folder("APPDATA")?.join(CONFIG_FILE_NAME))
}

/// Where settings are saved: `%APPDATA%\Hexway\settings.ini`, with its save
/// points in `%LOCALAPPDATA%\Hexway\backups`, which never roams. `None` when
/// `%APPDATA%` is unset; a missing `%LOCALAPPDATA%` leaves no backup folder,
/// and nothing is then saved.
pub fn default_settings_paths() -> Option<SettingsPaths> {
    Some(SettingsPaths {
        settings_file: hexway_folder("APPDATA")?.join(SETTINGS_FILE_NAME),
        backup_directory: hexway_folder("LOCALAPPDATA").map(|folder| folder.join("backups")),
    })
}

/// The `Hexway` folder under the folder an environment variable names.
pub(in crate::config) fn hexway_folder(variable: &str) -> Option<PathBuf> {
    product_folder(variable, "Hexway")
}

/// A product's own folder, such as `Hexpick`, under the folder an
/// environment variable names. `None` when the variable is unset or empty.
pub(in crate::config) fn product_folder(variable: &str, product: &str) -> Option<PathBuf> {
    let base = std::env::var_os(variable).filter(|value| !value.is_empty())?;
    Some(PathBuf::from(base).join(product))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{hexway_folder, product_folder};
    use std::path::PathBuf;

    #[test]
    fn a_product_folder_sits_under_the_variable_s_folder_and_hexway_s_is_one() {
        // Read only: the variables are this session's own, never set here.
        let roaming = PathBuf::from(std::env::var_os("APPDATA").expect("APPDATA is set"));
        assert_eq!(product_folder("APPDATA", "Hexpick"), Some(roaming.join("Hexpick")));
        assert_eq!(hexway_folder("APPDATA"), Some(roaming.join("Hexway")));
        assert_eq!(hexway_folder("LOCALAPPDATA"), product_folder("LOCALAPPDATA", "Hexway"));
        assert_ne!(product_folder("LOCALAPPDATA", "Hexpick"), hexway_folder("LOCALAPPDATA"));
        assert_eq!(product_folder("HEXWAY_TEST_VARIABLE_NEVER_SET", "Hexpick"), None);
    }
}
