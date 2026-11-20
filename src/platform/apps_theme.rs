//! Whether apps draw in the light theme, as set in Windows' colours. Read
//! only. A packaged app's logo can be drawn differently in each theme, so
//! what was drawn under one is not trusted under the other.

// -- Crate Imports --
use super::registry_read::{Hive, dword};

const PERSONALIZE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Whether apps use the light theme; a value never set reads as light,
/// which is Windows' own default.
pub fn apps_use_light_theme() -> bool {
    dword(Hive::User, PERSONALIZE_KEY, "AppsUseLightTheme") != Some(0)
}
