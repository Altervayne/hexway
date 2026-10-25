//! Watching one process's menus open and close: an out-of-context event hook
//! for the menu events of that process alone, on the UI thread, held only
//! while the hidden icons' face waits on an app's menu. The callback queues
//! what the menu did and notes the tray's pending event before the
//! re-entrancy guard, so a menu event that lands inside a nested pump is
//! delayed, never dropped. The hook goes with the watch.

// -- Std Imports --
use std::cell::{Cell, RefCell};

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_MENUEND, EVENT_SYSTEM_MENUPOPUPEND, EVENT_SYSTEM_MENUPOPUPSTART, EVENT_SYSTEM_MENUSTART,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

// -- Crate Imports --
use crate::platform::callback_guard::caught;
use crate::platform::message_loop::with_current_handler;
use crate::platform::system_event::{SystemEvent, note_system_event};
use crate::tray::MenuSignal;

/// The most menu events kept between reads; a menu makes a handful.
const MOST_SIGNALS: usize = 32;

thread_local! {
    static MENU_SIGNALS: RefCell<Vec<MenuSignal>> = const { RefCell::new(Vec::new()) };
    /// The hook now watching, by its handle's bits: an event a hook already
    /// gone queued never counts against the menu a newer one waits on.
    static CURRENT_HOOK: Cell<isize> = const { Cell::new(0) };
}

/// The menu event hook on one process. Dropped on the UI thread, which
/// `UnhookWinEvent` requires.
pub struct MenuWatch {
    hook: HWINEVENTHOOK,
}

impl MenuWatch {
    /// Watch the menus of the process `process_id`; `None` when the hook
    /// cannot be set, or for process zero, which would watch every process.
    pub fn start(process_id: u32) -> Option<MenuWatch> {
        if process_id == 0 {
            return None;
        }
        MENU_SIGNALS.with(|signals| signals.borrow_mut().clear());
        // SAFETY: an out-of-context hook on one process, with a callback that
        // touches only this thread's own state.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_MENUSTART,
                EVENT_SYSTEM_MENUPOPUPEND,
                None,
                Some(receive_menu_event),
                process_id,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if hook.is_invalid() {
            return None;
        }
        CURRENT_HOOK.with(|current| current.set(hook.0 as isize));
        Some(MenuWatch { hook })
    }
}

impl Drop for MenuWatch {
    fn drop(&mut self) {
        // SAFETY: the hook was installed on this thread and is removed once.
        unsafe {
            let _ = UnhookWinEvent(self.hook);
        }
        CURRENT_HOOK.with(|current| {
            if current.get() == self.hook.0 as isize {
                current.set(0);
            }
        });
        MENU_SIGNALS.with(|signals| signals.borrow_mut().clear());
    }
}

/// Take what the watched menus did since the last call, in order.
pub fn take_menu_signals() -> Vec<MenuSignal> {
    MENU_SIGNALS.with(|signals| std::mem::take(&mut *signals.borrow_mut()))
}

/// The hook's callback. It runs inside any pump on this thread, nested ones
/// included, so it only queues and notes.
unsafe extern "system" fn receive_menu_event(
    hook: HWINEVENTHOOK,
    event: u32,
    _window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    // A panic here answers nothing: unwinding into Windows would end Hexway.
    let _ = caught(|| note_menu_event(hook.0 as isize, event));
}

fn note_menu_event(hook: isize, event: u32) {
    if hook == 0 || CURRENT_HOOK.with(Cell::get) != hook {
        return;
    }
    let signal = match event {
        EVENT_SYSTEM_MENUSTART => MenuSignal::Started,
        EVENT_SYSTEM_MENUPOPUPSTART => MenuSignal::PopupOpened,
        EVENT_SYSTEM_MENUPOPUPEND => MenuSignal::PopupClosed,
        EVENT_SYSTEM_MENUEND => MenuSignal::Ended,
        _ => return,
    };
    MENU_SIGNALS.with(|signals| {
        let mut signals = signals.borrow_mut();
        if signals.len() < MOST_SIGNALS {
            signals.push(signal);
        } else if let Some(last) = signals.last_mut() {
            // Past the cap only how it ends matters.
            *last = signal;
        }
    });
    note_system_event(SystemEvent::TrayChanged);
    with_current_handler(|_| {});
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CURRENT_HOOK, MenuWatch, note_menu_event, take_menu_signals};
    use crate::tray::MenuSignal;
    use windows::Win32::UI::WindowsAndMessaging::{EVENT_SYSTEM_MENUEND, EVENT_SYSTEM_MENUPOPUPSTART};

    #[test]
    fn only_the_current_hook_s_events_count_and_process_zero_is_never_watched() {
        assert!(MenuWatch::start(0).is_none(), "zero would watch every process");
        take_menu_signals();
        CURRENT_HOOK.with(|current| current.set(41));
        note_menu_event(40, EVENT_SYSTEM_MENUPOPUPSTART);
        assert!(take_menu_signals().is_empty(), "a hook already gone");
        note_menu_event(41, EVENT_SYSTEM_MENUPOPUPSTART);
        note_menu_event(41, EVENT_SYSTEM_MENUEND);
        assert_eq!(take_menu_signals(), [MenuSignal::PopupOpened, MenuSignal::Ended]);
        CURRENT_HOOK.with(|current| current.set(0));
        note_menu_event(0, EVENT_SYSTEM_MENUEND);
        assert!(take_menu_signals().is_empty(), "no hook watching");
    }
}
