//! Hearing other programs' windows change place while a dock needs to know: a
//! window maximized, restored, snapped by the keyboard or moved by its own
//! program tells nobody else. One out-of-context hook per process that has a
//! listed window, so what moves in any other process, the pointer and the
//! shell among them, never reaches Hexway. The callback keeps top-level
//! windows alone, reads nothing of them, and notes one pending event, so a
//! burst is one read. The hooks go with the watch.

// -- Std Imports --
use std::cell::{Cell, RefCell};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, EVENT_OBJECT_LOCATIONCHANGE, GA_ROOT, GetAncestor, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    OBJID_WINDOW, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

// -- Crate Imports --
use super::foreign_window::is_cloaked;
use super::frame_bounds::visible_rect;
use crate::platform::callback_guard::caught;
use crate::platform::message_loop::with_current_handler;
use crate::platform::monitor::ScreenRectangle;
use crate::platform::system_event::{SystemEvent, note_system_event};

/// The most windows kept between reads; past it a read looks at them all.
const MOST_PLACED: usize = 64;

thread_local! {
    static PLACED: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    /// Whether a person drags or sizes an app window of Hexway's own: a thread
    /// runs one such loop at a time.
    static OWN_DRAG: Cell<bool> = const { Cell::new(false) };
    /// Each maximized window with its screen, where nothing but a change of
    /// that is noted; `None` where every move is.
    static MAXIMIZED: RefCell<Option<Vec<(isize, isize)>>> = const { RefCell::new(None) };
}

/// The hooks, by the process each listens to. Dropped on the UI thread, which
/// `UnhookWinEvent` requires.
#[derive(Default)]
pub struct PlacedWatch {
    hooks: Vec<(u32, HWINEVENTHOOK)>,
}

impl PlacedWatch {
    /// Listen to `processes` and to no other: hooks they no longer need go. A
    /// process that cannot be listened to is asked again the next time.
    pub fn follow(&mut self, processes: &[u32]) {
        self.hooks.retain(|(process, hook)| processes.contains(process) || unhook(*hook));
        for process in processes {
            let heard = self.hooks.iter().any(|(heard, _)| heard == process);
            if *process != 0 && !heard && let Some(hook) = hook(*process) {
                self.hooks.push((*process, hook));
            }
        }
    }

    /// Note every move of what is listened to.
    pub fn heed_all(&self) {
        MAXIMIZED.with(|known| *known.borrow_mut() = None);
    }

    /// Note a window only when it is maximized, no longer is, or is so on
    /// another screen, from how `windows` stand now: no other move does any
    /// work.
    pub fn heed_maximized(&self, windows: &[isize]) {
        let maximized = windows.iter().filter_map(|window| Some((*window, maximized_on(*window)?))).collect();
        MAXIMIZED.with(|known| *known.borrow_mut() = Some(maximized));
    }
}

impl Drop for PlacedWatch {
    fn drop(&mut self) {
        for (_, hook) in self.hooks.drain(..) {
            unhook(hook);
        }
        PLACED.with(|placed| placed.borrow_mut().clear());
        self.heed_all();
    }
}

/// The screen the window with `bits` is maximized on, if it is.
fn maximized_on(bits: isize) -> Option<isize> {
    // SAFETY: reads which monitor a window is on; any handle value is
    // accepted.
    is_maximized(bits).then(|| unsafe { MonitorFromWindow(HWND(bits as *mut _), MONITOR_DEFAULTTONEAREST) }.0 as isize)
}

/// Whether `window`, maximized on the screen `now` if it is, was otherwise in
/// `known`, which then holds it as it is.
fn took_other_form(known: &mut Vec<(isize, isize)>, window: isize, now: Option<isize>) -> bool {
    let before = known.iter().find(|(held, _)| *held == window).map(|(_, screen)| *screen);
    if before == now {
        return false;
    }
    known.retain(|(held, _)| *held != window);
    known.extend(now.map(|screen| (window, screen)));
    true
}

/// Take a hook out. Always false: it is kept no longer.
fn unhook(hook: HWINEVENTHOOK) -> bool {
    // SAFETY: the hook was installed on this thread and is removed once.
    let _ = unsafe { UnhookWinEvent(hook) };
    false
}

fn hook(process: u32) -> Option<HWINEVENTHOOK> {
    // SAFETY: an out-of-context hook on one process, with a callback that
    // touches only this thread's own state.
    let hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            None,
            Some(receive_placed),
            process,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    (!hook.is_invalid()).then_some(hook)
}

/// Take the windows that changed place since the last call.
pub fn take_placed_windows() -> Vec<isize> {
    PLACED.with(|placed| std::mem::take(&mut *placed.borrow_mut()))
}

/// The hooks' callback. It runs inside any pump on this thread, nested ones
/// included, so it only queues and notes.
unsafe extern "system" fn receive_placed(
    _hook: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    // A panic here answers nothing: unwinding into Windows would end Hexway.
    let _ = caught(|| {
        if window.0.is_null() || object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 {
            return;
        }
        // SAFETY: reads the window's root locally; any handle value is accepted.
        if unsafe { GetAncestor(window, GA_ROOT) } != window {
            return;
        }
        let bits = window.0 as isize;
        let heeded = MAXIMIZED.with(|known| {
            known.borrow_mut().as_mut().is_none_or(|known| took_other_form(known, bits, maximized_on(bits)))
        });
        if !heeded {
            return;
        }
        PLACED.with(|placed| note(&mut placed.borrow_mut(), bits));
        note_system_event(SystemEvent::WindowsPlaced);
        with_current_handler(|_| {});
    });
}

/// An app window of Hexway's own changed place, which the hooks leave out; a
/// drag says so once, when it ends.
pub(in crate::platform) fn note_own_window_placed(window: HWND) {
    if own_window_dragged() {
        return;
    }
    PLACED.with(|placed| note(&mut placed.borrow_mut(), window.0 as isize));
    note_system_event(SystemEvent::WindowsPlaced);
}

/// A drag of an app window of Hexway's own began or ended.
pub(in crate::platform) fn note_own_drag(began: bool) {
    OWN_DRAG.with(|drag| drag.set(began));
}

/// Whether an app window of Hexway's own is being dragged or sized.
pub fn own_window_dragged() -> bool {
    OWN_DRAG.with(Cell::get)
}

fn note(placed: &mut Vec<isize>, window: isize) {
    if placed.len() < MOST_PLACED && !placed.contains(&window) {
        placed.push(window);
    }
}

/// Whether the window with `bits` is maximized now.
pub fn is_maximized(bits: isize) -> bool {
    // SAFETY: a plain query; any handle value is accepted.
    unsafe { IsZoomed(HWND(bits as *mut core::ffi::c_void)) }.as_bool()
}

/// Where the window with `bits` shows on the desktop now: its visible frame, a
/// maximized one's cut to its own screen, which it hangs over by its borders.
/// `None` while it is gone, hidden, minimized or on another desktop. Nothing is
/// sent to the window, so a hung one answers as fast as any.
pub fn standing_frame(bits: isize) -> Option<ScreenRectangle> {
    let window = HWND(bits as *mut core::ffi::c_void);
    // SAFETY: plain queries of the window manager; any handle value is
    // accepted.
    let stands = unsafe {
        IsWindow(Some(window)).as_bool() && IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool()
    };
    if !stands || is_cloaked(window) {
        return None;
    }
    let frame = visible_rect(window)?;
    if !is_maximized(bits) {
        return Some(frame);
    }
    Some(own_screen(window).map_or(frame, |screen| cut_to(frame, screen)))
}

/// The bounds of the screen holding most of `window`.
fn own_screen(window: HWND) -> Option<ScreenRectangle> {
    let mut information = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: the nearest-monitor flag always yields a monitor; the info is
    // sized with `cbSize` set.
    let read = unsafe { GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut information) };
    let RECT { left, top, right, bottom } = information.rcMonitor;
    read.as_bool().then_some(ScreenRectangle { left, top, right, bottom })
}

fn cut_to(frame: ScreenRectangle, screen: ScreenRectangle) -> ScreenRectangle {
    ScreenRectangle {
        left: frame.left.max(screen.left),
        top: frame.top.max(screen.top),
        right: frame.right.min(screen.right),
        bottom: frame.bottom.min(screen.bottom),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MOST_PLACED, cut_to, note, note_own_drag, own_window_dragged, standing_frame, took_other_form};
    use crate::platform::ScreenRectangle;

    #[test]
    fn a_burst_from_one_window_is_one_entry_and_the_queue_is_bounded() {
        let mut placed = Vec::new();
        for _ in 0..500 {
            note(&mut placed, 7);
        }
        assert_eq!(placed, [7]);
        note_own_drag(true);
        assert!(own_window_dragged());
        note_own_drag(false);
        assert!(!own_window_dragged());
        for window in 0..500 {
            note(&mut placed, window);
        }
        assert_eq!(placed.len(), MOST_PLACED);
    }

    #[test]
    fn a_window_is_noted_by_its_form_and_screen_alone_where_nothing_else_matters() {
        let mut known = vec![(7, 1)];
        assert!(!took_other_form(&mut known, 7, Some(1)), "drawn again where it is");
        assert!(!took_other_form(&mut known, 8, None), "one that is moved about");
        assert!(took_other_form(&mut known, 7, Some(2)) && !took_other_form(&mut known, 7, Some(2)), "sent to another screen");
        assert!(took_other_form(&mut known, 7, None) && !took_other_form(&mut known, 7, None), "restored");
        assert!(took_other_form(&mut known, 8, Some(1)), "maximized");
        assert_eq!(known, [(8, 1)]);
    }

    #[test]
    fn a_maximized_window_hangs_over_no_neighbour() {
        let screen = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };
        let frame = ScreenRectangle { left: -8, top: 24, right: 1928, bottom: 1088 };
        assert_eq!(cut_to(frame, screen), ScreenRectangle { left: 0, top: 24, right: 1920, bottom: 1080 });
    }

    #[test]
    fn a_window_that_is_gone_stands_nowhere() {
        assert_eq!(standing_frame(0), None);
        assert_eq!(standing_frame(0x7FFF_FFF1), None);
    }
}
