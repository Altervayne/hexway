//! The configuration model and its loader. Holds the persisted `AppConfig` and
//! the per-monitor docking preferences, reads them once from a human-editable INI
//! file at startup, and degrades to defaults on any failure so a missing or
//! malformed file never stops the bar from running. A leaf module: pure std, no
//! `unsafe`, and it names no `ui`/`app`/`render` type — the app maps these values
//! outward at construction.

// -- Std Imports --
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

// -- Crate Imports --
mod app_config;
mod docking;
mod ini;

// The persisted model, assembled by the loader and mapped outward by `AppState`
// at construction. `BarConfig`/`MonitoringConfig` are reached through
// `AppConfig`'s fields, so they need no separate re-export.
pub use app_config::AppConfig;

// `LauncherConfig` and its `LauncherEntry` back the hub's item list, which the
// application builds from config. They are re-exported both because they are
// `AppConfig::launcher`'s public type (so they must be reachable) and for that
// coming hub wiring — which does not consume them by name yet.
#[expect(
    unused_imports,
    reason = "re-exported for the hub's launcher items, which are not built yet"
)]
pub use app_config::{LauncherConfig, LauncherEntry};

// `DockEdge` is shared: `AppState` reads it per monitor and the platform appbar
// maps it to an `ABE_*` edge. The preference types stay internal — `AppState`
// merges them through `DockingConfiguration::preference_or_default` rather than
// naming them.
pub use docking::DockEdge;

// ##########
// # Loader #
// ##########

/// The roaming per-user config path, `%APPDATA%\Hexway\config.ini`.
///
/// `%APPDATA%` (Roaming) is the conventional store for hand-editable per-user
/// application config on Windows, and reading it from the environment keeps
/// `config` free of any FFI or `windows` dependency. An interactive desktop
/// session always sets it; if it is somehow absent there is no path to resolve
/// and the caller has nothing to load, so it falls back to defaults.
pub fn default_config_path() -> Option<PathBuf> {
    let roaming_application_data = std::env::var("APPDATA").ok()?;
    let mut path = PathBuf::from(roaming_application_data);
    path.push("Hexway");
    path.push("config.ini");
    Some(path)
}

/// Load the configuration from a file, degrading to defaults on every failure.
///
/// This is infallible to its caller by design: a missing file is a silent
/// first-run default (with a friendly hint), and an unreadable or malformed file
/// logs house-style and still returns a running config. The path is a parameter,
/// not hard-coded, leaving a seam for a future `--config`/portable-mode override.
/// It never opens the file for writing, so it can never clobber the user's file.
pub fn load(path: &Path) -> AppConfig {
    let contents = match std::fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(read_error) if read_error.kind() == ErrorKind::NotFound => {
            eprintln!(
                "hexway: no config at {}; using defaults (create it to customise)",
                path.display()
            );
            return AppConfig::default();
        }
        Err(read_error) => {
            eprintln!(
                "hexway: could not read config at {}: {read_error}; using defaults",
                path.display()
            );
            return AppConfig::default();
        }
    };

    match ini::parse_app_config(&contents) {
        Ok(config) => config,
        Err(parse_error) => {
            eprintln!(
                "hexway: config at {} is malformed: {parse_error}; using defaults",
                path.display()
            );
            AppConfig::default()
        }
    }
}
