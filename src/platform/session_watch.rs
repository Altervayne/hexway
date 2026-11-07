//! The session's lock and switch, as the host hears them: registered for its
//! own session's changes, the host gets `WM_WTSSESSION_CHANGE` when the
//! session is locked, switched away from, unlocked or switched back to. Each
//! becomes a pending event, delivered when no handler is on the stack. The
//! registration is withdrawn on drop, before the host goes. Whether the
//! session is locked now can also be read, for a wake or an unlock heard
//! late or out of order.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK,
    WTS_SESSIONSTATE_UNLOCK, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSRegisterSessionNotification,
    WTSSessionInfoEx, WTSUnRegisterSessionNotification,
};
use windows::core::PWSTR;
use windows::Win32::UI::WindowsAndMessaging::{
    WTS_CONSOLE_CONNECT, WTS_CONSOLE_DISCONNECT, WTS_REMOTE_CONNECT, WTS_REMOTE_DISCONNECT, WTS_SESSION_LOCK,
    WTS_SESSION_UNLOCK,
};

// -- Crate Imports --
use super::message_loop::with_current_handler;
use super::system_event::{SystemEvent, note_system_event};
use super::window::WindowHandle;
use super::window_state::is_host_window;

/// The host's registration for its session's changes, withdrawn on drop.
pub struct SessionWatch {
    host: WindowHandle,
}

impl SessionWatch {
    /// Register `host` for the changes of the session it runs in, or `None`
    /// when Windows refuses.
    pub fn register(host: WindowHandle) -> Option<SessionWatch> {
        // SAFETY: registers the host window, ours and alive; withdrawn in
        // `drop`.
        let registered = unsafe { WTSRegisterSessionNotification(host.hwnd(), NOTIFY_FOR_THIS_SESSION) };
        registered.is_ok().then_some(SessionWatch { host })
    }
}

impl Drop for SessionWatch {
    fn drop(&mut self) {
        // SAFETY: withdraws the registration this value owns.
        unsafe {
            let _ = WTSUnRegisterSessionNotification(self.host.hwnd());
        }
    }
}

/// Whether this session is locked now: `None` when Windows cannot say.
pub fn session_locked() -> Option<bool> {
    let mut buffer = PWSTR::null();
    let mut bytes = 0;
    // SAFETY: asks for this session's extended information into a buffer
    // Windows allocates, freed below on every path.
    let asked = unsafe {
        WTSQuerySessionInformationW(Some(WTS_CURRENT_SERVER_HANDLE), WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut buffer, &mut bytes)
    };
    if asked.is_err() || buffer.is_null() {
        return None;
    }
    let flags = (bytes as usize >= size_of::<WTSINFOEXW>()).then(|| {
        // SAFETY: the buffer holds a whole `WTSINFOEXW`, checked by its size;
        // level 1 is the only level Windows answers with.
        unsafe {
            let information = &*(buffer.0 as *const WTSINFOEXW);
            (information.Level == 1).then_some(information.Data.WTSInfoExLevel1.SessionFlags as u32)
        }
    });
    // SAFETY: the buffer Windows allocated above, freed once.
    unsafe { WTSFreeMemory(buffer.0 as *mut core::ffi::c_void) };
    match flags.flatten()? {
        WTS_SESSIONSTATE_LOCK => Some(true),
        WTS_SESSIONSTATE_UNLOCK => Some(false),
        _ => None,
    }
}

/// Answer `WM_WTSSESSION_CHANGE`: on the host, a lock or a switch away
/// becomes `SessionLocked`, an unlock or a switch back `SessionUnlocked`.
pub(super) fn receive_session_change(window: HWND, wparam: WPARAM, _lparam: LPARAM) -> LRESULT {
    if let Some(event) = session_event(wparam.0 as u32).filter(|_| is_host_window(window)) {
        note_system_event(event);
        with_current_handler(|_| {});
    }
    LRESULT(0)
}

/// The pending event a session change of `kind` becomes, if any.
fn session_event(kind: u32) -> Option<SystemEvent> {
    match kind {
        WTS_SESSION_LOCK | WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT => Some(SystemEvent::SessionLocked),
        WTS_SESSION_UNLOCK | WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT => Some(SystemEvent::SessionUnlocked),
        _ => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::session_event;
    use crate::platform::system_event::SystemEvent;
    use windows::Win32::UI::WindowsAndMessaging::{
        WTS_CONSOLE_CONNECT, WTS_CONSOLE_DISCONNECT, WTS_REMOTE_DISCONNECT, WTS_SESSION_LOCK, WTS_SESSION_LOGON,
        WTS_SESSION_UNLOCK,
    };

    #[test]
    fn a_lock_or_a_switch_away_locks_and_an_unlock_or_a_switch_back_unlocks() {
        for kind in [WTS_SESSION_LOCK, WTS_CONSOLE_DISCONNECT, WTS_REMOTE_DISCONNECT] {
            assert_eq!(session_event(kind), Some(SystemEvent::SessionLocked), "{kind}");
        }
        for kind in [WTS_SESSION_UNLOCK, WTS_CONSOLE_CONNECT] {
            assert_eq!(session_event(kind), Some(SystemEvent::SessionUnlocked), "{kind}");
        }
        assert_eq!(session_event(WTS_SESSION_LOGON), None, "another change is no event");
    }
}
