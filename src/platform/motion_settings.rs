//! What Windows says about motion and timing: whether client-area animations
//! are on, whether a contrast theme is, the caret's blink period, the double-click time and rectangle, how long a
//! notification stays, the menu delay before a submenu opens, whether access
//! keys are underlined (both read as a menu opens), and how long a held key
//! may wait before it repeats. A change to the
//! animation setting, the contrast theme or Filter Keys arrives as a `WM_SETTINGCHANGE` broadcast, which the host
//! notes as a pending event.

// -- Std Imports --
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::UI::Accessibility::{FILTERKEYS, HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{
    FKF_FILTERKEYSON, GetCaretBlinkTime, GetSystemMetrics, SM_CXDOUBLECLK, SM_CYDOUBLECLK, SPI_GETCLIENTAREAANIMATION,
    SPI_GETFILTERKEYS, SPI_GETHIGHCONTRAST, SPI_GETKEYBOARDCUES, SPI_GETMENUSHOWDELAY, SPI_GETMESSAGEDURATION,
    SPI_SETCLIENTAREAANIMATION, SPI_SETFILTERKEYS, SPI_SETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::BOOL;

/// What `GetCaretBlinkTime` returns when the caret does not blink.
const NO_BLINK: u32 = u32::MAX;
/// Windows' own menu delay, and the longest one kept, in milliseconds.
const DEFAULT_MENU_DELAY: u32 = 400;
const LONGEST_MENU_DELAY: u32 = 2000;
/// A held key repeats within 1 s at Windows' slowest setting, and within what
/// the person chose with Filter Keys on; this much more may pass on the way.
const SLOWEST_REPEAT: u32 = 1000;
const REPEAT_LATENESS: u32 = 200;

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

/// Whether a contrast theme is on. A failed query reads as off.
pub fn contrast_theme_on() -> bool {
    contrast_theme() == Some(true)
}

/// Whether a contrast theme is on, or `None` when Windows would not say.
pub fn contrast_theme() -> Option<bool> {
    let size = size_of::<HIGHCONTRASTW>() as u32;
    let mut contrast = HIGHCONTRASTW { cbSize: size, ..Default::default() };
    // SAFETY: the out-parameter is a `HIGHCONTRASTW` that says its own size.
    let queried = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            size,
            Some((&mut contrast as *mut HIGHCONTRASTW).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    queried.is_ok().then(|| contrast.dwFlags.contains(HCF_HIGHCONTRASTON))
}

/// Whether a `WM_SETTINGCHANGE` with this `wParam` reports the animation
/// setting, a contrast theme coming or going, or a change to Filter Keys.
pub(super) fn is_motion_setting(setting: usize) -> bool {
    [SPI_SETCLIENTAREAANIMATION, SPI_SETHIGHCONTRAST, SPI_SETFILTERKEYS].iter().any(|action| action.0 as usize == setting)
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

/// The longest a held key waits before it repeats, in milliseconds, Filter
/// Keys counted in.
pub fn longest_repeat_wait() -> u16 {
    let size = size_of::<FILTERKEYS>() as u32;
    let mut filter = FILTERKEYS { cbSize: size, ..Default::default() };
    // SAFETY: the out-parameter is a `FILTERKEYS` that says its own size.
    let queried = unsafe {
        SystemParametersInfoW(
            SPI_GETFILTERKEYS,
            size,
            Some((&mut filter as *mut FILTERKEYS).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    let on = queried.is_ok() && filter.dwFlags & FKF_FILTERKEYSON != 0;
    repeat_wait(on.then_some((filter.iDelayMSec, filter.iRepeatMSec)))
}

/// `longest_repeat_wait` with Filter Keys' delay and repeat, when it is on.
fn repeat_wait(filter: Option<(u32, u32)>) -> u16 {
    let slowest = filter.map_or(SLOWEST_REPEAT, |(delay, repeat)| SLOWEST_REPEAT.max(delay).max(repeat));
    u16::try_from(slowest.saturating_add(REPEAT_LATENESS)).unwrap_or(u16::MAX)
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
    use super::{is_motion_setting, menu_delay, repeat_wait};
    use std::time::Duration;

    #[test]
    fn the_menu_delay_keeps_within_two_seconds_and_defaults_to_windows_own() {
        assert_eq!(menu_delay(Some(0)), Duration::ZERO);
        assert_eq!(menu_delay(Some(250)), Duration::from_millis(250));
        assert_eq!(menu_delay(Some(2000)), Duration::from_millis(2000));
        assert_eq!(menu_delay(Some(60_000)), Duration::from_millis(2000), "a registry value past reason");
        assert_eq!(menu_delay(None), Duration::from_millis(400), "unreadable");
    }

    #[test]
    fn a_change_to_filter_keys_is_heard() {
        assert!(is_motion_setting(0x33), "SPI_SETFILTERKEYS");
        assert!(!is_motion_setting(0));
    }

    #[test]
    fn a_held_key_may_wait_as_long_as_filter_keys_says() {
        assert_eq!(repeat_wait(None), 1_200);
        assert_eq!(repeat_wait(Some((2_000, 500))), 2_200);
        assert_eq!(repeat_wait(Some((300, 2_000))), 2_200);
        assert_eq!(repeat_wait(Some((300, 300))), 1_200, "never less than without it");
        assert_eq!(repeat_wait(Some((u32::MAX, 0))), u16::MAX);
    }
}
