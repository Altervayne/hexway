//! What Windows says about motion and timing: whether client-area animations
//! are on, the caret's blink period, the double-click time and rectangle, how long a
//! notification stays, the menu delay before a submenu opens, and whether
//! access keys are underlined (both read as a menu opens). A change to the
//! animation setting arrives as a `WM_SETTINGCHANGE` broadcast, which the host
//! notes as a pending event.

// -- Std Imports --
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCaretBlinkTime, GetSystemMetrics, SM_CXDOUBLECLK, SM_CYDOUBLECLK, SPI_GETCLIENTAREAANIMATION,
    SPI_GETKEYBOARDCUES, SPI_GETMENUSHOWDELAY, SPI_GETMESSAGEDURATION, SPI_SETCLIENTAREAANIMATION,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::BOOL;

/// What `GetCaretBlinkTime` returns when the caret does not blink.
const NO_BLINK: u32 = u32::MAX;
/// Windows' own menu delay, and the longest one kept, in milliseconds.
const DEFAULT_MENU_DELAY: u32 = 400;
const LONGEST_MENU_DELAY: u32 = 2000;

/// Whether Windows animates its own windows ("Animation effects"). A failed
/// query reads as on.
pub fn animations_enabled() -> bool {
    let mut enabled = BOOL(1);
    // SAFETY: the out-parameter is a valid `BOOL` for this query.
    let queried = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut enabled as *mut BOOL).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    queried.is_err() || enabled.as_bool()
}

/// Half a caret blink cycle, or `None` when the caret does not blink.
pub fn caret_blink_half_period() -> Option<Duration> {
    // SAFETY: a parameterless query.
    let milliseconds = unsafe { GetCaretBlinkTime() };
    (milliseconds != NO_BLINK && milliseconds != 0)
        .then(|| Duration::from_millis(u64::from(milliseconds)))
}

/// Whether a `WM_SETTINGCHANGE` with this `wParam` reports the animation
/// setting.
pub(super) fn is_animation_setting(setting: usize) -> bool {
    setting == SPI_SETCLIENTAREAANIMATION.0 as usize
}

/// How long Windows keeps a notification up ("Show notifications for"),
/// five seconds when it cannot be read.
pub fn message_duration() -> Duration {
    let mut seconds = 0u32;
    // SAFETY: the out-parameter is a valid `u32` for this query.
    let queried = unsafe {
        SystemParametersInfoW(
            SPI_GETMESSAGEDURATION,
            0,
            Some((&mut seconds as *mut u32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    let seconds = if queried.is_ok() && seconds > 0 { seconds } else { 5 };
    Duration::from_secs(u64::from(seconds))
}

/// The system double-click time: a second click on a window button inside it
/// after one that activated a window does nothing.
pub fn double_click_time() -> Duration {
    // SAFETY: a parameterless query of a system setting.
    let milliseconds = unsafe { GetDoubleClickTime() };
    Duration::from_millis(u64::from(milliseconds))
}

/// How far apart, across and down in physical pixels, two clicks may be
/// and still make a double click; Windows' 4 by 4 when it cannot be read.
pub fn double_click_rect() -> (i32, i32) {
    // SAFETY: parameterless queries of system metrics.
    let (across, down) = unsafe { (GetSystemMetrics(SM_CXDOUBLECLK), GetSystemMetrics(SM_CYDOUBLECLK)) };
    let known = |value: i32| if value > 0 { value } else { 4 };
    (known(across), known(down))
}

/// Whether Windows underlines access keys ("Underline access keys"). A
/// failed query reads as off.
pub fn keyboard_cues() -> bool {
    let mut underlined = BOOL(0);
    // SAFETY: the out-parameter is a valid `BOOL` for this query.
    let queried = unsafe {
        SystemParametersInfoW(
            SPI_GETKEYBOARDCUES,
            0,
            Some((&mut underlined as *mut BOOL).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    queried.is_ok() && underlined.as_bool()
}

/// How long the pointer rests on a menu row before its submenu opens
/// ("MenuShowDelay"), Windows' 400 ms when it cannot be read.
pub fn menu_show_delay() -> Duration {
    let mut milliseconds = 0u32;
    // SAFETY: the out-parameter is a valid `u32` for this query.
    let queried = unsafe {
        SystemParametersInfoW(
            SPI_GETMENUSHOWDELAY,
            0,
            Some((&mut milliseconds as *mut u32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    menu_delay(queried.is_ok().then_some(milliseconds))
}

/// The menu delay Windows gave, kept within 0 to 2 s; its default when none.
fn menu_delay(milliseconds: Option<u32>) -> Duration {
    Duration::from_millis(u64::from(milliseconds.unwrap_or(DEFAULT_MENU_DELAY).min(LONGEST_MENU_DELAY)))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::menu_delay;
    use std::time::Duration;

    #[test]
    fn the_menu_delay_keeps_within_two_seconds_and_defaults_to_windows_own() {
        assert_eq!(menu_delay(Some(0)), Duration::ZERO);
        assert_eq!(menu_delay(Some(250)), Duration::from_millis(250));
        assert_eq!(menu_delay(Some(2000)), Duration::from_millis(2000));
        assert_eq!(menu_delay(Some(60_000)), Duration::from_millis(2000), "a registry value past reason");
        assert_eq!(menu_delay(None), Duration::from_millis(400), "unreadable");
    }
}
