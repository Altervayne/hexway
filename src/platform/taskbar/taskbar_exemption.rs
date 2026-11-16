//! Showing one window of the Windows taskbar on purpose while Hexway holds
//! it, so Explorer looks at it again and lets go of a strip it kept reserving
//! while hidden. For as long as it is shown on purpose, at most 2 s, the
//! window is exempt: no look hides it again, and its show is never heard, so
//! it is neither counted against the takeover nor taken for a layout pass.
//! Without the exemption every re-hide path would fight the show. UI thread.

// -- Std Imports --
use std::cell::Cell;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{IsWindow, SW_HIDE, SW_SHOWNA, ShowWindowAsync};

// -- Crate Imports --
use super::windows_taskbar::TASKBAR_CLASSES;
use crate::platform::foreign::class_of;

/// The longest a window stays exempt.
pub const EXEMPT_LIMIT: Duration = Duration::from_secs(2);

/// A window shown on purpose, and until when it is exempt.
type Exemption = (isize, Instant);

thread_local! {
    static EXEMPT: Cell<Option<Exemption>> = const { Cell::new(None) };
}

/// Whether `exemption` exempts `window` at `now`.
fn exempts(exemption: Option<Exemption>, window: isize, now: Instant) -> bool {
    exemption.is_some_and(|(exempt, until)| exempt == window && now < until)
}

/// The exemption shown on purpose at `now` for `wanted`, held to the limit.
fn exemption_from(window: isize, now: Instant, wanted: Duration) -> Exemption {
    (window, now + wanted.min(EXEMPT_LIMIT))
}

/// Whether `window` is shown on purpose now.
pub(super) fn exempt(window: isize) -> bool {
    exempts(EXEMPT.get(), window, Instant::now())
}

/// The window with the handle bits `window`, when it is still a window of
/// the taskbar's classes: a handle read earlier may name a window that is
/// gone, or one that took its number since.
fn taskbar_window(window: isize) -> Option<HWND> {
    let handle = HWND(window as *mut core::ffi::c_void);
    // SAFETY: `IsWindow` only checks the handle, live or stale.
    let live = unsafe { IsWindow(Some(handle)) }.as_bool();
    let class = if live { class_of(handle) } else { String::new() };
    (live && TASKBAR_CLASSES.iter().any(|taskbar| class.eq_ignore_ascii_case(taskbar))).then_some(handle)
}

/// Show the taskbar window `window` without activating it, exempt for
/// `wanted`, at most `EXEMPT_LIMIT`. Only one window is exempt at a time.
/// Returns whether it was still a taskbar window to show.
pub fn show_taskbar_window(window: isize, wanted: Duration) -> bool {
    let Some(handle) = taskbar_window(window) else {
        return false;
    };
    EXEMPT.set(Some(exemption_from(window, Instant::now(), wanted)));
    // SAFETY: a handle just checked to name a window of the taskbar's
    // classes; it asks that window to show, without waiting. Should it go in
    // between, the call fails and changes nothing.
    unsafe {
        let _ = ShowWindowAsync(handle, SW_SHOWNA);
    }
    true
}

/// Hide the taskbar window `window` shown on purpose, whichever process owns
/// it now, when it is still a taskbar window.
pub fn hide_taskbar_window(window: isize) {
    if let Some(handle) = taskbar_window(window) {
        // SAFETY: as in `show_taskbar_window`: a checked handle, asked to
        // hide without waiting; a window gone in between ignores it.
        unsafe {
            let _ = ShowWindowAsync(handle, SW_HIDE);
        }
    }
}

/// End the exemption: the looks hide that window again from now on.
pub fn end_taskbar_exemption() {
    EXEMPT.set(None);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EXEMPT_LIMIT, exemption_from, exempts};
    use std::time::{Duration, Instant};

    #[test]
    fn only_the_window_shown_on_purpose_is_exempt_and_never_past_two_seconds() {
        let shown = Instant::now();
        let exemption = Some(exemption_from(7, shown, Duration::from_secs(10)));
        assert!(exempts(exemption, 7, shown));
        assert!(exempts(exemption, 7, shown + Duration::from_millis(1999)));
        assert!(!exempts(exemption, 7, shown + EXEMPT_LIMIT), "no longer exempt after 2 s");
        assert!(!exempts(exemption, 8, shown), "another window");
        assert!(!exempts(None, 7, shown));
        let short = Some(exemption_from(7, shown, Duration::from_millis(500)));
        assert!(!exempts(short, 7, shown + Duration::from_millis(500)));
        assert_eq!(EXEMPT_LIMIT, Duration::from_secs(2));
    }
}
