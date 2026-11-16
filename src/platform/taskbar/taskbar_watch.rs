//! Hearing the Windows taskbar show again while Hexway hides it: one
//! out-of-context `EVENT_OBJECT_SHOW` hook, scoped to the `explorer.exe`
//! that owns the taskbar, so a display change, a new screen's taskbar or an
//! Explorer whim that shows it again is heard at once, with no timer. The
//! callback only notes the event and the window it names; the app decides
//! whether to hide again, and a hide by level tells the windows it finds
//! shown with no event heard. A window Hexway shows on purpose is not heard.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, EVENT_OBJECT_SHOW, GetClassNameW, OBJID_WINDOW, WINEVENT_OUTOFCONTEXT,
};

// -- Crate Imports --
use super::show_notes::{forget_notes, note_heard};
use super::taskbar_exemption::exempt;
use super::windows_taskbar::TASKBAR_CLASSES;
use crate::platform::callback_guard::caught;
use crate::platform::message_loop::with_current_handler;
use crate::platform::system_event::{SystemEvent, note_system_event};

/// The hook while it runs, removed on drop, on the thread that set it.
pub struct TaskbarShowWatch {
    hook: HWINEVENTHOOK,
    process: u32,
}

impl TaskbarShowWatch {
    /// Watch the windows of the process `process` show. `None` when the
    /// hook cannot be set.
    pub fn start(process: u32) -> Option<TaskbarShowWatch> {
        // SAFETY: an out-of-context hook on one process, with a callback
        // that touches only this thread's own pending events.
        let hook = unsafe {
            SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(receive_show), process, 0, WINEVENT_OUTOFCONTEXT)
        };
        (!hook.is_invalid()).then_some(TaskbarShowWatch { hook, process })
    }

    /// The process it watches: a restarted Explorer is another one.
    pub fn process(&self) -> u32 {
        self.process
    }
}

impl Drop for TaskbarShowWatch {
    fn drop(&mut self) {
        // SAFETY: the hook was set on this thread and is removed once.
        unsafe {
            let _ = UnhookWinEvent(self.hook);
        }
        forget_notes();
    }
}

/// The hook's callback: a window of the taskbar's classes showed.
unsafe extern "system" fn receive_show(
    _hook: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    // A panic here is the panic hook's: the hook's own call answers nothing.
    let _ = caught(|| note_taskbar_shown(window, object, child));
}

/// Whether a show of a window of the class `class` is heard: one of the
/// taskbar's classes, not the window shown on purpose (`exempt`).
fn heard_show(class: &str, exempt: bool) -> bool {
    !exempt && TASKBAR_CLASSES.iter().any(|taskbar| class.eq_ignore_ascii_case(taskbar))
}

/// Note the event when `window` is a whole window of the taskbar's classes,
/// unless it was shown on purpose.
fn note_taskbar_shown(window: HWND, object: i32, child: i32) {
    if window.0.is_null() || object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 {
        return;
    }
    let mut name = [0u16; 32];
    // SAFETY: reads a window's class name into a local buffer of its length.
    let length = unsafe { GetClassNameW(window, &mut name) };
    let class = String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or(0).min(name.len())]);
    if heard_show(&class, exempt(window.0 as isize)) {
        note_heard(window.0 as isize);
        note_system_event(SystemEvent::TaskbarShown);
        with_current_handler(|_| {});
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::heard_show;

    #[test]
    fn a_taskbar_window_shown_on_purpose_is_never_heard() {
        assert!(heard_show("Shell_SecondaryTrayWnd", false));
        assert!(heard_show("shell_traywnd", false));
        assert!(!heard_show("Shell_SecondaryTrayWnd", true), "not counted, no layout pass");
        assert!(!heard_show("Progman", false));
    }
}
