//! The switch to another desktop, as the hook's own thread hears it. A
//! low-level hook hears nothing of the secure desktop, the one of Ctrl+Alt+Del
//! and of the consent prompt, so a button let go there is never heard. Windows
//! cannot be asked for it either: a press a hook swallowed never enters its key
//! state, which shows such a button up while it is held.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{EVENT_SYSTEM_DESKTOPSWITCH, WINEVENT_OUTOFCONTEXT};

/// What Windows calls on the watching thread, inside its message wait.
pub(super) type OnSwitch = unsafe extern "system" fn(HWINEVENTHOOK, u32, HWND, i32, i32, u32, u32);

/// The watch, ended as it drops, on the thread that started it.
pub(super) struct DesktopWatch(HWINEVENTHOOK);

impl DesktopWatch {
    /// Have `on_switch` called on this thread at each switch, to another
    /// desktop and back.
    pub(super) fn start(on_switch: OnSwitch) -> Option<DesktopWatch> {
        let event = EVENT_SYSTEM_DESKTOPSWITCH;
        // SAFETY: an out-of-context hook, called on this thread alone, which
        // drops it before it ends.
        let hook = unsafe { SetWinEventHook(event, event, None, Some(on_switch), 0, 0, WINEVENT_OUTOFCONTEXT) };
        if hook.is_invalid() {
            eprintln!("hexway: the switch to another desktop is not heard");
            return None;
        }
        Some(DesktopWatch(hook))
    }
}

impl Drop for DesktopWatch {
    fn drop(&mut self) {
        // SAFETY: the hook this value owns, on the thread that set it.
        let _ = unsafe { UnhookWinEvent(self.0) };
    }
}
