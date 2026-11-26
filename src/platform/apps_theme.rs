//! Whether apps and the shell draw in the light theme, as set in Windows'
//! colours. Read only. A packaged app's logo can be drawn differently in each
//! theme, so what was drawn under one is not trusted under the other; the
//! shell's own setting (the taskbar and Start) is the ground Hexway follows
//! when its mode is `system`.

// -- Crate Imports --
use super::registry_read::{Hive, dword};

const PERSONALIZE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Whether apps use the light theme; a value never set reads as light,
/// which is Windows' own default.
pub fn apps_use_light_theme() -> bool {
    dword(Hive::User, PERSONALIZE_KEY, "AppsUseLightTheme") != Some(0)
}

/// Whether the taskbar and Start use the light theme; a value never set or
/// unreadable reads as dark, Hexway's own default.
pub fn system_uses_light_theme() -> bool {
    dword(Hive::User, PERSONALIZE_KEY, "SystemUsesLightTheme").is_some_and(|value| value != 0)
}
