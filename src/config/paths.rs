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
    let base = std::env::var_os(variable).filter(|value| !value.is_empty())?;
    Some(PathBuf::from(base).join("Hexway"))
}
