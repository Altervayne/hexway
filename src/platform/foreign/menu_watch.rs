//! Watching an app's menu while the hidden icons' face waits on it, on the UI
//! thread, through out-of-context event hooks held only for that wait:
//! Windows' menu events of the icon's own process; top-level windows showing,
//! uncloaking, hiding or going, from any process, since a toolkit that draws
//! its own menu may draw it from a helper process; a window of a followed
//! process moving, since a toolkit may reuse a popup it showed before; and
//! the foreground moving. What is read of a window never sends it anything.
//! The callback queues what it saw and notes the tray's pending event before
//! the re-entrancy guard, so an event that lands inside a nested pump is
//! delayed, never dropped. An event from a hook already gone never counts,
//! and every hook goes with the watch. With the shell trace on, each event
//! is said on stderr: its kind, the window's class, styles and owner, and
//! its process, never its title.

// -- Std Imports --
use std::cell::RefCell;

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW,
    EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MENUEND, EVENT_SYSTEM_MENUPOPUPEND,
    EVENT_SYSTEM_MENUPOPUPSTART, EVENT_SYSTEM_MENUSTART, GA_ROOT, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetAncestor,
    GetWindow, GetWindowLongPtrW, GetWindowTextW, IsWindowVisible, OBJID_WINDOW, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

// -- Crate Imports --
use super::foreign_window::{class_of, process_facts, process_of};
use super::taskbar_rule::is_immersive_class;
use super::window_enumeration::is_hexway_window;
use crate::platform::callback_guard::caught;
use crate::platform::message_loop::with_current_handler;
use crate::platform::system_event::{SystemEvent, note_system_event};
use crate::platform::trace_menu_hold;
use crate::tray::{MenuSignal, WindowLook};

/// The most events kept between reads; they are read as they arrive.
const MOST_SIGNALS: usize = 128;

thread_local! {
    static MENU_SIGNALS: RefCell<Vec<MenuSignal>> = const { RefCell::new(Vec::new()) };
    /// The hooks now watching, by their handles' bits.
    static CURRENT_HOOKS: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    /// The windows reported showing: only these are reported hiding.
    static REPORTED: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    /// The processes the menu is followed in: their windows moving count.
    static FOLLOWED: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

/// The event hooks of one wait. Dropped on the UI thread, which
/// `UnhookWinEvent` requires.
pub struct MenuWatch {
    hooks: Vec<HWINEVENTHOOK>,
}

impl MenuWatch {
    /// Watch the menu the icon owned by the process `process_id` shows;
    /// `None` when its menu events cannot be watched, or for process zero.
    pub fn start(process_id: u32) -> Option<MenuWatch> {
        if process_id == 0 {
            return None;
        }
        clear_state();
        let menus = hook((EVENT_SYSTEM_MENUSTART, EVENT_SYSTEM_MENUPOPUPEND), process_id)?;
        let others = [
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_UNCLOAKED, EVENT_OBJECT_UNCLOAKED),
            (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        ];
        let hooks: Vec<HWINEVENTHOOK> =
            std::iter::once(menus).chain(others.into_iter().filter_map(|range| hook(range, 0))).collect();
        CURRENT_HOOKS.with(|current| current.borrow_mut().extend(hooks.iter().map(|hook| hook.0 as isize)));
        FOLLOWED.with(|followed| followed.borrow_mut().push(process_id));
        trace_menu_hold(|| format!("watching {} for the icon's process {process_id}", hooks.len()));
        Some(MenuWatch { hooks })
    }

    /// Follow the menu in `processes` too: their windows moving count.
    pub fn follow_processes(&self, processes: &[u32]) {
        FOLLOWED.with(|followed| {
            let mut followed = followed.borrow_mut();
            followed.clear();
            followed.extend_from_slice(processes);
        });
    }
}

impl Drop for MenuWatch {
    fn drop(&mut self) {
        for hook in self.hooks.drain(..) {
            // SAFETY: each hook was installed on this thread and is removed once.
            unsafe {
                let _ = UnhookWinEvent(hook);
            }
        }
        clear_state();
    }
}

/// Install one out-of-context hook for `range` on `process_id` (zero for
/// every process but this one).
fn hook((first, last): (u32, u32), process_id: u32) -> Option<HWINEVENTHOOK> {
    // SAFETY: an out-of-context hook whose callback touches only this
    // thread's own state.
    let hook = unsafe {
        SetWinEventHook(
            first,
            last,
            None,
            Some(receive_menu_event),
            process_id,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    (!hook.is_invalid()).then_some(hook)
}

fn clear_state() {
    CURRENT_HOOKS.with(|current| current.borrow_mut().clear());
    REPORTED.with(|reported| reported.borrow_mut().clear());
    FOLLOWED.with(|followed| followed.borrow_mut().clear());
    MENU_SIGNALS.with(|signals| signals.borrow_mut().clear());
}

/// Take what the watched menu did since the last call, in order.
pub fn take_menu_signals() -> Vec<MenuSignal> {
    MENU_SIGNALS.with(|signals| std::mem::take(&mut *signals.borrow_mut()))
}

/// The hooks' callback. It runs inside any pump on this thread, nested ones
/// included, so it only reads, queues and notes.
unsafe extern "system" fn receive_menu_event(
    hook: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    // A panic here answers nothing: unwinding into Windows would end Hexway.
    let _ = caught(|| note_menu_event(hook.0 as isize, event, (window, object, child)));
}

fn note_menu_event(hook: isize, event: u32, (window, object, child): (HWND, i32, i32)) {
    let current = CURRENT_HOOKS.with(|current| current.borrow().contains(&hook));
    if hook == 0 || !current {
        return;
    }
    let bits = window.0 as isize;
    let is_window = !window.0.is_null() && object == OBJID_WINDOW.0 && child == CHILDID_SELF as i32;
    let signal = match event {
        EVENT_SYSTEM_MENUSTART => Some(MenuSignal::Started),
        EVENT_SYSTEM_MENUPOPUPSTART => Some(MenuSignal::PopupOpened),
        EVENT_SYSTEM_MENUPOPUPEND => Some(MenuSignal::PopupClosed),
        EVENT_SYSTEM_MENUEND => Some(MenuSignal::Ended),
        EVENT_OBJECT_SHOW | EVENT_OBJECT_UNCLOAKED if is_window => shown(window),
        // A popup a toolkit reuses moves into place instead of showing again.
        EVENT_OBJECT_LOCATIONCHANGE if is_window && !was_reported(bits) && is_followed(window) => shown(window),
        EVENT_OBJECT_HIDE | EVENT_OBJECT_DESTROY if is_window && was_reported(bits) => {
            Some(MenuSignal::Hidden { window: bits })
        }
        EVENT_SYSTEM_FOREGROUND if !window.0.is_null() => process_of(window).map(|process| {
            let look = look_of(window);
            if look.is_some() {
                report(bits);
            }
            MenuSignal::Foreground { window: bits, process, look, ours: is_hexway_window(bits) }
        }),
        _ => None,
    };
    let Some(signal) = signal else {
        return;
    };
    trace_menu_hold(|| event_line(&signal, window));
    MENU_SIGNALS.with(|signals| {
        let mut signals = signals.borrow_mut();
        if signals.len() < MOST_SIGNALS {
            signals.push(signal);
        } else if let Some(last) = signals.last_mut() {
            // Past the cap only the newest matters.
            *last = signal;
        }
    });
    note_system_event(SystemEvent::TrayChanged);
    with_current_handler(|_| {});
}

/// A top-level window that showed, with its process and look; none for a
/// child window, one of Windows' own shell surfaces, or one unreadable.
fn shown(window: HWND) -> Option<MenuSignal> {
    // SAFETY: reads the window's root locally; any handle value is accepted.
    let root = unsafe { GetAncestor(window, GA_ROOT) };
    if root != window || is_immersive_class(&class_of(window)) {
        return None;
    }
    let process = process_of(window)?;
    let look = look_of(window)?;
    report(window.0 as isize);
    Some(MenuSignal::Shown { window: window.0 as isize, process, look })
}

/// What a visible window looks like, as its styles say; `None` while it
/// does not show. Its title is only asked whether it has one.
fn look_of(window: HWND) -> Option<WindowLook> {
    // SAFETY: each call reads the window's own state; the title of another
    // process's window is read as stored, sending it nothing.
    unsafe {
        if !IsWindowVisible(window).as_bool() {
            return None;
        }
        let (style, extended) = styles_of(window);
        let mut first = [0u16; 2];
        Some(WindowLook {
            captioned: style & WS_CAPTION.0 == WS_CAPTION.0,
            titled: GetWindowTextW(window, &mut first) > 0,
            app_window: extended & WS_EX_APPWINDOW.0 != 0,
            popup: style & WS_POPUP.0 != 0,
            owned: GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.0.is_null()),
            tool: extended & WS_EX_TOOLWINDOW.0 != 0,
            topmost: extended & WS_EX_TOPMOST.0 != 0,
        })
    }
}

/// A window's style and extended style.
fn styles_of(window: HWND) -> (u32, u32) {
    // SAFETY: reads of the window's own state on any handle.
    unsafe {
        (
            GetWindowLongPtrW(window, GWL_STYLE) as u32,
            GetWindowLongPtrW(window, GWL_EXSTYLE) as u32,
        )
    }
}

/// Whether `window` belongs to a process the menu is followed in.
fn is_followed(window: HWND) -> bool {
    process_of(window).is_some_and(|process| FOLLOWED.with(|followed| followed.borrow().contains(&process)))
}

/// The trace's line for one event: its kind, then the window's class,
/// styles, owner and process, never its title.
fn event_line(signal: &MenuSignal, window: HWND) -> String {
    let kind = match signal {
        MenuSignal::Started => "menu start",
        MenuSignal::PopupOpened => "menu popup start",
        MenuSignal::PopupClosed => "menu popup end",
        MenuSignal::Ended => "menu end",
        MenuSignal::Shown { .. } => "shown",
        MenuSignal::Hidden { .. } => "hidden",
        MenuSignal::Foreground { .. } => "foreground",
    };
    if window.0.is_null() {
        return kind.to_owned();
    }
    let (style, extended) = styles_of(window);
    // SAFETY: a read of the window's owner on any handle.
    let owner = unsafe { GetWindow(window, GW_OWNER) }.map_or(0, |owner| owner.0 as isize);
    let process = process_of(window).unwrap_or(0);
    let image = process_facts(process).image_path;
    let program = image.rsplit(['\\', '/']).next().unwrap_or_default().to_owned();
    format!(
        "{kind} 0x{:X} class {:?} style 0x{style:08X} ex 0x{extended:08X} owner 0x{owner:X} pid {process} {program} -> {signal:?}",
        window.0 as isize,
        class_of(window),
    )
}

fn report(window: isize) {
    REPORTED.with(|reported| {
        let mut reported = reported.borrow_mut();
        if !reported.contains(&window) {
            reported.push(window);
        }
    });
}

fn was_reported(window: isize) -> bool {
    REPORTED.with(|reported| reported.borrow().contains(&window))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CURRENT_HOOKS, MenuWatch, note_menu_event, report, take_menu_signals};
    use crate::tray::MenuSignal;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        CHILDID_SELF, EVENT_OBJECT_HIDE, EVENT_SYSTEM_MENUEND, EVENT_SYSTEM_MENUPOPUPSTART, OBJID_WINDOW,
    };

    const NONE: (HWND, i32, i32) = (HWND(std::ptr::null_mut()), 0, 0);

    #[test]
    fn only_the_current_hooks_events_count_and_process_zero_is_never_watched() {
        assert!(MenuWatch::start(0).is_none(), "zero names no owner");
        take_menu_signals();
        CURRENT_HOOKS.with(|current| *current.borrow_mut() = vec![41, 42]);
        note_menu_event(40, EVENT_SYSTEM_MENUPOPUPSTART, NONE);
        assert!(take_menu_signals().is_empty(), "a hook already gone");
        note_menu_event(41, EVENT_SYSTEM_MENUPOPUPSTART, NONE);
        note_menu_event(42, EVENT_SYSTEM_MENUEND, NONE);
        assert_eq!(take_menu_signals(), [MenuSignal::PopupOpened, MenuSignal::Ended]);
        CURRENT_HOOKS.with(|current| current.borrow_mut().clear());
        note_menu_event(0, EVENT_SYSTEM_MENUEND, NONE);
        assert!(take_menu_signals().is_empty(), "no hook watching");
    }

    #[test]
    fn only_a_window_reported_showing_is_reported_hiding() {
        take_menu_signals();
        CURRENT_HOOKS.with(|current| *current.borrow_mut() = vec![41]);
        let window = |bits: isize| (HWND(bits as *mut core::ffi::c_void), OBJID_WINDOW.0, CHILDID_SELF as i32);
        note_menu_event(41, EVENT_OBJECT_HIDE, window(0x77));
        assert!(take_menu_signals().is_empty(), "never seen showing");
        report(0x78);
        note_menu_event(41, EVENT_OBJECT_HIDE, window(0x78));
        assert_eq!(take_menu_signals(), [MenuSignal::Hidden { window: 0x78 }]);
        CURRENT_HOOKS.with(|current| current.borrow_mut().clear());
    }
}
