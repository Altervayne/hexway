//! Whether apps and the shell draw in the light theme, as set in Windows'
//! colours. Read only. A packaged app's logo can be drawn differently in each
//! theme, so what was drawn under one is not trusted under the other; the
//! shell's own setting (the taskbar and Start) is the ground Hexway follows
//! when its mode is `system`.

// -- Windows Imports --
use windows::Win32::Foundation::LPARAM;
use windows::Win32::UI::WindowsAndMessaging::WM_SETTINGCHANGE;
use windows::core::PCWSTR;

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

/// Whether `message` is a `WM_SETTINGCHANGE` naming "ImmersiveColorSet":
/// Windows' light or dark switch, or its accent colour, changed. Windows
/// sends several for one switch.
pub(super) fn is_colour_set_change(message: u32, lparam: LPARAM) -> bool {
    if message != WM_SETTINGCHANGE {
        return false;
    }
    let name = PCWSTR(lparam.0 as *const u16);
    if name.is_null() {
        return false;
    }
    // SAFETY: a `WM_SETTINGCHANGE` that names a section passes it as a
    // NUL-terminated string valid for the message's handling.
    unsafe { name.to_string() }.is_ok_and(|name| name.eq_ignore_ascii_case("ImmersiveColorSet"))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LPARAM, WM_SETTINGCHANGE, is_colour_set_change};
    use windows::Win32::UI::WindowsAndMessaging::WM_TIMECHANGE;

    #[test]
    fn only_a_setting_change_naming_the_colour_set_is_a_colour_change() {
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (exact, lower, other, region) =
            (wide("ImmersiveColorSet"), wide("immersivecolorset"), wide("Environment"), wide("intl"));
        let named = |name: &[u16]| LPARAM(name.as_ptr() as isize);
        assert!(is_colour_set_change(WM_SETTINGCHANGE, named(&exact)));
        assert!(is_colour_set_change(WM_SETTINGCHANGE, named(&lower)), "any case");
        assert!(!is_colour_set_change(WM_SETTINGCHANGE, named(&other)));
        assert!(!is_colour_set_change(WM_SETTINGCHANGE, named(&region)));
        assert!(!is_colour_set_change(WM_SETTINGCHANGE, LPARAM(0)), "no name");
        assert!(!is_colour_set_change(WM_TIMECHANGE, named(&exact)), "another message");
    }
}
