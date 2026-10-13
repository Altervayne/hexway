//! What Windows says about motion and timing: whether client-area animations
//! are on, the caret's blink period, the double-click time, and how long a
//! notification stays. A change to the
//! animation setting arrives as a `WM_SETTINGCHANGE` broadcast, which the host
//! notes as a pending event.

// -- Std Imports --
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCaretBlinkTime, SPI_GETCLIENTAREAANIMATION, SPI_GETMESSAGEDURATION, SPI_SETCLIENTAREAANIMATION,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::BOOL;

/// What `GetCaretBlinkTime` returns when the caret does not blink.
const NO_BLINK: u32 = u32::MAX;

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
