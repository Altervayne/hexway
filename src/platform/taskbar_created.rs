//! Explorer's registered broadcasts Hexway listens for: `TaskbarCreated`,
//! which says Explorer restarted, and `TaskbarButtonCreated`, after which an
//! app sets its overlay and progress again. Hexway broadcasts
//! `TaskbarCreated` itself while it holds the tray role, so its host notes
//! that one and does not take it for a restart.

// -- Std Imports --
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{ChangeWindowMessageFilterEx, MSGFLT_ALLOW, RegisterWindowMessageW};
use windows::core::w;

/// The registered `TaskbarCreated` message id, or zero when registration failed.
static TASKBAR_CREATED_MESSAGE: OnceLock<u32> = OnceLock::new();

pub(super) fn taskbar_created_message() -> u32 {
    // SAFETY: registers (or looks up) a named message; the string is static.
    *TASKBAR_CREATED_MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

static TASKBAR_BUTTON_CREATED_MESSAGE: OnceLock<u32> = OnceLock::new();

/// The `TaskbarButtonCreated` message id, zero when registration failed: an
/// app sets its overlay and progress again when its window hears it.
pub(super) fn taskbar_button_created_message() -> u32 {
    // SAFETY: registers (or looks up) a named message; the string is static.
    *TASKBAR_BUTTON_CREATED_MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) })
}

/// Whether `message` is Explorer's `TaskbarCreated` broadcast.
pub(super) fn is_taskbar_created(message: u32) -> bool {
    matches_registered_message(message, taskbar_created_message())
}

/// Whether `message` is the registered message `registered`. A zero id means the
/// registration failed and matches nothing: zero is `WM_NULL`, which must never
/// read as a broadcast.
pub(super) fn matches_registered_message(message: u32, registered: u32) -> bool {
    registered != 0 && message == registered
}

/// When Hexway itself last broadcast `TaskbarCreated`, until the host hears it.
static OWN_TASKBAR_CREATED: Mutex<Option<Instant>> = Mutex::new(None);
/// How long the host takes a `TaskbarCreated` for Hexway's own broadcast.
const OWN_BROADCAST_WINDOW: Duration = Duration::from_secs(3);

/// Hexway is about to broadcast `TaskbarCreated` itself, holding the tray
/// role: the host must not take it for an Explorer restart.
pub(super) fn note_own_taskbar_created() {
    if let Ok(mut noted) = OWN_TASKBAR_CREATED.lock() {
        *noted = Some(Instant::now());
    }
}

/// Whether a `TaskbarCreated` the host just heard is Hexway's own, noted in
/// the last few seconds: each noted broadcast is heard once.
pub(super) fn take_own_taskbar_created() -> bool {
    let Ok(mut noted) = OWN_TASKBAR_CREATED.lock() else {
        return false;
    };
    noted.take().is_some_and(|at| at.elapsed() < OWN_BROADCAST_WINDOW)
}

/// Let `TaskbarCreated` reach `window` even when Hexway runs elevated, where
/// UIPI would filter it out of Explorer's unelevated broadcast. The result is
/// ignored on purpose: the call changes nothing for an unelevated process.
pub(super) fn allow_taskbar_created(window: HWND) {
    let message = taskbar_created_message();
    if message == 0 {
        return;
    }
    // SAFETY: a valid window owned by this thread; no change-filter struct.
    unsafe {
        let _ = ChangeWindowMessageFilterEx(window, message, MSGFLT_ALLOW, None);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::matches_registered_message;

    #[test]
    fn a_failed_registration_never_matches_the_null_message() {
        assert!(!matches_registered_message(0, 0));
    }

    #[test]
    fn a_registered_id_matches_only_itself() {
        assert!(matches_registered_message(0xC123, 0xC123));
        assert!(!matches_registered_message(0xC124, 0xC123));
    }

    #[test]
    fn hexway_s_own_broadcast_is_heard_once_and_never_after_its_window() {
        use super::{note_own_taskbar_created, take_own_taskbar_created};
        assert!(!take_own_taskbar_created());
        note_own_taskbar_created();
        assert!(take_own_taskbar_created());
        assert!(!take_own_taskbar_created(), "the next one is Explorer's");
    }
}
