//! Live tracking of other processes' windows, on the UI thread: the shell
//! hook on the host for windows created, destroyed, retitled, flashing,
//! replaced by a ghost, or moved to another screen; and four narrow,
//! out-of-context event hooks for what the shell hook does not report:
//! foreground changes, minimize and restore, cloaking, and a person dragging a
//! window. Both only mark the dirty set and note a pending event before the
//! re-entrancy guard, so a change that lands inside a nested pump is delayed,
//! never dropped. The event callback holds no pointer to anything, so a late
//! call after the hooks are gone is harmless.

// -- Std Imports --
use std::cell::Cell;
use std::sync::OnceLock;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, ChangeWindowMessageFilterEx, DeregisterShellHookWindow, EVENT_OBJECT_CLOAKED,
    EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZESTART, MSGFLT_ALLOW,
    OBJID_WINDOW, RegisterShellHookWindow, RegisterWindowMessageW, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS,
};
use windows::core::w;

// -- Crate Imports --
use super::window_changes::{
    ShellHookNotice, WindowChange, decode_shell_hook, mark_replacement, mark_window,
};
use super::shell_surface::{shell_surface_of, traced_window};
use super::window_enumeration::is_hexway_window;
use crate::platform::callback_guard::caught;
use crate::platform::message_loop::with_current_handler;
use crate::platform::mouse_activation::follow_foreground;
use crate::platform::system_event::{SystemEvent, note_system_event};
use crate::platform::tray::trace_foreground_change;
use crate::platform::window::WindowHandle;

/// The four event ranges, each as narrow as what it serves.
const EVENT_RANGES: [(u32, u32); 4] = [
    (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
    (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
    (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
    (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
];

// ################
// # Window watch #
// ################

/// The shell hook registration and the event hooks. Dropped on the UI thread,
/// which `UnhookWinEvent` requires, before the host goes.
pub struct WindowWatch {
    host: HWND,
    hooks: Vec<HWINEVENTHOOK>,
    shell_hook: bool,
}

impl WindowWatch {
    /// Register the shell hook on `host` and install the event hooks. What
    /// fails to register is left out and said once on stderr; the list then
    /// still follows every reconcile.
    pub fn start(host: WindowHandle) -> WindowWatch {
        let host = host.hwnd();
        let message = shell_hook_message();
        // Explorer runs unelevated; an elevated Hexway hears its hook only once
        // the message is allowed through. Changes nothing otherwise.
        if message != 0 {
            // SAFETY: a valid window owned by this thread; no filter struct.
            unsafe {
                let _ = ChangeWindowMessageFilterEx(host, message, MSGFLT_ALLOW, None);
            }
        }
        // SAFETY: registers this thread's own host for the shell's notices.
        let shell_hook = message != 0 && unsafe { RegisterShellHookWindow(host) }.as_bool();
        let hooks: Vec<HWINEVENTHOOK> = EVENT_RANGES
            .iter()
            .map(|&(first, last)| {
                // SAFETY: an out-of-context hook on every process but ours, with
                // a callback that touches only this thread's own state.
                unsafe {
                    SetWinEventHook(
                        first,
                        last,
                        None,
                        Some(receive_window_event),
                        0,
                        0,
                        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                    )
                }
            })
            .filter(|hook| !hook.is_invalid())
            .collect();
        if !shell_hook || hooks.len() < EVENT_RANGES.len() {
            eprintln!(
                "hexway: some window changes cannot be followed live; the window list catches up \
                 when Start opens"
            );
        }
        WindowWatch {
            host,
            hooks,
            shell_hook,
        }
    }

    /// Register the shell hook again after Explorer restarted. The event hooks
    /// belong to this thread and survive.
    pub fn renew(&mut self) {
        // SAFETY: deregisters, then registers, this thread's own host.
        unsafe {
            if self.shell_hook {
                let _ = DeregisterShellHookWindow(self.host);
            }
            self.shell_hook =
                shell_hook_message() != 0 && RegisterShellHookWindow(self.host).as_bool();
        }
    }
}

impl Drop for WindowWatch {
    fn drop(&mut self) {
        // SAFETY: each hook was installed on this thread and is removed once;
        // the host is still alive, as it drops after this.
        unsafe {
            for hook in self.hooks.drain(..) {
                let _ = UnhookWinEvent(hook);
            }
            if self.shell_hook {
                let _ = DeregisterShellHookWindow(self.host);
            }
        }
    }
}

// #############
// # Callbacks #
// #############

/// The registered shell hook message id, or zero when registration failed.
pub(in crate::platform) fn shell_hook_message() -> u32 {
    static SHELL_HOOK_MESSAGE: OnceLock<u32> = OnceLock::new();
    // SAFETY: registers (or looks up) a named message; the string is static.
    *SHELL_HOOK_MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) })
}

/// Whether `message` is the shell hook's.
pub(in crate::platform) fn is_shell_hook(message: u32) -> bool {
    let registered = shell_hook_message();
    registered != 0 && message == registered
}

thread_local! {
    /// The ghost a `HSHELL_WINDOWREPLACING` named, until the matching
    /// `HSHELL_WINDOWREPLACED` names the window it replaced.
    static REPLACING: Cell<isize> = const { Cell::new(0) };
}

/// Answer a shell hook notice on the host: mark the window it names and note
/// the pending event. Called before the guard, so it is never dropped.
pub(in crate::platform) fn receive_shell_hook(wparam: usize, lparam: LPARAM) {
    let window = lparam.0;
    match decode_shell_hook(wparam) {
        Some(ShellHookNotice::Changed(change))
            if !counts_shell_notice(window, change, is_hexway_window) =>
        {
            return;
        }
        Some(ShellHookNotice::Changed(change)) => mark_window(window, change),
        Some(ShellHookNotice::Replacing) => REPLACING.with(|replacing| replacing.set(window)),
        Some(ShellHookNotice::Language) => {
            note_system_event(SystemEvent::InputLanguageChanged);
            with_current_handler(|_| {});
            return;
        }
        Some(ShellHookNotice::Replaced) => {
            let ghost = REPLACING.with(|replacing| replacing.replace(0));
            mark_window(window, WindowChange::REPLACED);
            if ghost != 0 {
                mark_window(ghost, WindowChange::REPLACED);
                mark_replacement(window, ghost);
            }
        }
        None => return,
    }
    deliver_window_changes();
}

/// Whether a shell hook notice of `change` to `window` counts: one naming no
/// window never does (an activation of nothing would end the record of the
/// window in front), and Hexway's own windows never count as the window in
/// front.
fn counts_shell_notice(
    window: isize,
    change: WindowChange,
    is_ours: impl Fn(isize) -> bool,
) -> bool {
    window != 0 && !(change.contains(WindowChange::ACTIVATED) && is_ours(window))
}

/// The event hooks' callback. It runs inside any pump on this thread, nested
/// ones included, so it only marks and notes.
unsafe extern "system" fn receive_window_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    // A panic here answers nothing: unwinding into Windows would end Hexway.
    let _ = caught(|| note_window_event(event, window, object, child));
}

/// Mark `window` with the change `event` makes and deliver it.
fn note_window_event(event: u32, window: HWND, object: i32, child: i32) {
    if window.0.is_null() || object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 {
        return;
    }
    let change = match event {
        EVENT_SYSTEM_FOREGROUND => {
            trace_foreground_change(|| traced_window(window));
            let ours = is_hexway_window(window.0 as isize);
            let surface = if ours { None } else { shell_surface_of(window) };
            follow_foreground(window, ours, surface);
            WindowChange::ACTIVATED
        }
        EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND => WindowChange::MINIMIZED,
        EVENT_OBJECT_CLOAKED | EVENT_OBJECT_UNCLOAKED => WindowChange::CLOAKED,
        EVENT_SYSTEM_MOVESIZESTART => WindowChange::MOVE_SIZE_STARTED,
        EVENT_SYSTEM_MOVESIZEEND => WindowChange::MOVE_SIZE_ENDED,
        _ => return,
    };
    mark_window(window.0 as isize, change);
    deliver_window_changes();
}

/// Note the pending event and deliver it now when no handler is on the stack.
fn deliver_window_changes() {
    note_system_event(SystemEvent::WindowsChanged);
    with_current_handler(|_| {});
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::counts_shell_notice;
    use crate::platform::WindowChange;

    #[test]
    fn notices_of_nothing_and_of_our_own_activations_never_count() {
        let ours = |window: isize| window == 7;
        assert!(counts_shell_notice(5, WindowChange::ACTIVATED, ours));
        assert!(!counts_shell_notice(0, WindowChange::ACTIVATED, ours));
        assert!(!counts_shell_notice(0, WindowChange::REDRAWN, ours));
        assert!(!counts_shell_notice(7, WindowChange::ACTIVATED, ours));
        assert!(counts_shell_notice(7, WindowChange::REDRAWN, ours));
    }
}
