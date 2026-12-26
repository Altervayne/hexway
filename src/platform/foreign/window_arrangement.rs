//! Placing another process's window, for the arranger worker only: every call
//! here sends to the window and waits for its thread, which a hung app can
//! hold forever, so the UI thread never makes one. It places only Hexway's own
//! windows, which it answers for itself, then reads their size back. A
//! placement aims at the visible frame on a work area read fresh. A minimized
//! or maximized window first returns to its normal state through a round trip
//! of its own placement, never one computed here. A window moving to a screen
//! of another scale moves first, waits for its scale to follow, and only then
//! is sized, with its borders measured on the new screen. Nothing here
//! activates: only a window already in front may truly maximize; any other
//! gets a frame that fills the work area.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError, HWND};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_PER_MONITOR_AWARE, GetAwarenessFromDpiAwarenessContext, GetDpiForWindow,
    GetWindowDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOTOWNER, GetAncestor, GetForegroundWindow, GetWindowPlacement, IsHungAppWindow, IsIconic,
    IsZoomed, SW_MAXIMIZE, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetWindowPlacement, SetWindowPos, ShowWindow,
    WINDOWPLACEMENT,
};

// -- Crate Imports --
use super::foreign_window::ForeignWindow;
use super::frame_bounds::{outer_rect, visible_rect};
use super::own_window::{kept_size, scale_wait};
use super::placement_geometry::{Borders, centered_in, frame_in, moved_frame, overlaps, scale_move_origin};
use crate::platform::monitor::{ScreenRectangle, enumerate_monitors};

/// Between two looks at what a wait is for.
const SCALE_POLL: Duration = Duration::from_millis(10);
/// The longest a wait for the front to pass to a window lasts.
pub(super) const FRONT_WAIT: Duration = Duration::from_millis(250);

// ###########
// # Request #
// ###########

/// The frame a placement gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceFrame {
    /// Left, top, width, height, in ten-thousandths of the work area.
    Fractions([u16; 4]),
    /// The window's own size, centred, shrunk to fit.
    Centered,
    /// The window's own size where it is, or centred when it is on another
    /// screen.
    Kept,
    /// The window's own size where it is once it is mostly on the screen, or
    /// centred there: a window that only reaches over the edge moves too.
    Moved,
    /// This visible frame, in physical screen pixels: where a window was.
    Visible(ScreenRectangle),
}

/// The state a placement leaves the window in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceState {
    Normal,
    Maximized,
    Minimized,
}

/// Where to put a window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceTarget {
    /// The screen, by device name.
    pub screen: String,
    pub frame: PlaceFrame,
    pub state: PlaceState,
}

/// What a placement did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceOutcome {
    /// The window's visible frame is where it was sent.
    Placed(ScreenRectangle),
    /// The window took another frame: its own least or largest size won.
    Clamped(ScreenRectangle),
    /// The window refuses Hexway: it runs as administrator.
    Refused,
    /// The window took the request and stayed where it was.
    Unmoved,
    /// The move failed for a reason other than a refusal.
    Failed,
    /// The window is not responding; nothing was sent.
    Hung,
    /// The window is gone.
    Gone,
    /// The screen is not connected.
    NoScreen,
}

// #############
// # Placement #
// #############

/// Place `window` at `target`. Worker only, but for the thread's own window.
pub fn place_window(window: ForeignWindow, target: &PlaceTarget) -> PlaceOutcome {
    if !window.is_alive() {
        return PlaceOutcome::Gone;
    }
    let handle = window.handle();
    // SAFETY: a read of the window manager's own record of the window.
    if unsafe { IsHungAppWindow(handle) }.as_bool() {
        return PlaceOutcome::Hung;
    }
    let monitors = enumerate_monitors().unwrap_or_default();
    let Some(monitor) = monitors
        .iter()
        .find(|monitor| monitor.device_name.eq_ignore_ascii_case(&target.screen))
    else {
        return PlaceOutcome::NoScreen;
    };
    let work = monitor.work_area;
    if leave_minimized_or_maximized(handle) == Some(Denied) {
        return PlaceOutcome::Refused;
    }
    let Some(before) = visible_rect(handle) else {
        return PlaceOutcome::Gone;
    };
    let in_front = is_in_front(handle);
    let fills = target.state == PlaceState::Maximized && !in_front;
    let frame = if fills {
        work
    } else {
        match target.frame {
            PlaceFrame::Fractions(fractions) => frame_in(work, fractions),
            PlaceFrame::Centered => centered_in(work, (before.width(), before.height())),
            PlaceFrame::Kept if overlaps(before, work) => before,
            PlaceFrame::Kept => centered_in(work, kept_size(handle, before, monitor.dpi)),
            PlaceFrame::Moved => moved_frame(before, kept_size(handle, before, monitor.dpi), monitor.bounds, work),
            PlaceFrame::Visible(frame) => frame,
        }
    };
    follow_scale(handle, frame, work, monitor.dpi);
    let (Some(outer), Some(visible)) = (outer_rect(handle), visible_rect(handle)) else {
        return PlaceOutcome::Gone;
    };
    let rect = Borders::between(outer, visible).around(frame);
    // SAFETY: sends the window its new rectangle and waits for its thread;
    // neither order nor activation changes.
    let moved = unsafe {
        SetWindowPos(
            handle,
            None,
            rect.left,
            rect.top,
            rect.width(),
            rect.height(),
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER,
        )
    };
    if moved.is_err() {
        // SAFETY: reads this thread's last error right after the call.
        let denied = unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
        return match (denied, window.is_alive()) {
            (true, _) => PlaceOutcome::Refused,
            (false, true) => PlaceOutcome::Failed,
            (false, false) => PlaceOutcome::Gone,
        };
    }
    // SAFETY: shows the window in its final state; neither call activates
    // another window, and the maximize is for the window already in front.
    unsafe {
        match target.state {
            PlaceState::Minimized => {
                let _ = ShowWindow(handle, SW_SHOWMINNOACTIVE);
            }
            PlaceState::Maximized if in_front => {
                let _ = ShowWindow(handle, SW_MAXIMIZE);
            }
            PlaceState::Maximized | PlaceState::Normal => {}
        }
    }
    if target.state != PlaceState::Normal && !fills {
        return PlaceOutcome::Placed(frame);
    }
    match visible_rect(handle) {
        Some(after) if after == frame => PlaceOutcome::Placed(after),
        Some(after) if after == before && before != frame => PlaceOutcome::Unmoved,
        Some(after) => PlaceOutcome::Clamped(after),
        None => PlaceOutcome::Gone,
    }
}

/// A call the window refused: one run as administrator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Denied;

/// Bring a minimized or maximized window back to its normal state without
/// activating it. `Some(Denied)` only when the window refused the call; any
/// other failure lets the placement go on.
fn leave_minimized_or_maximized(handle: HWND) -> Option<Denied> {
    // SAFETY: reads of the window's state.
    let (minimized, maximized) = unsafe { (IsIconic(handle), IsZoomed(handle)) };
    if !minimized.as_bool() && !maximized.as_bool() {
        return None;
    }
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: a round trip of the window's own placement, its show command
    // changed to show it without activation.
    let placed = unsafe {
        GetWindowPlacement(handle, &mut placement).and_then(|()| {
            placement.showCmd = SW_SHOWNOACTIVATE.0 as u32;
            SetWindowPlacement(handle, &placement)
        })
    };
    // SAFETY: reads this thread's last error right after the calls.
    let denied = placed.is_err() && unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
    denied.then_some(Denied)
}

/// While the front passes from one process to another no window has it: wait
/// for the one that takes it, 250 ms at most, so a window just brought forward
/// counts as in front. Worker only, and only for a window given the front just
/// before: a run of windows that wait one after another holds the worker up.
pub fn wait_for_a_front() {
    // SAFETY: reads which window is in front.
    wait_while(|| unsafe { GetForegroundWindow() }.is_invalid(), FRONT_WAIT);
}

/// Wait while `none` holds, for `most` at most.
pub(super) fn wait_while(none: impl Fn() -> bool, most: Duration) {
    let deadline = Instant::now() + most;
    while none() && Instant::now() < deadline {
        std::thread::sleep(SCALE_POLL);
    }
}

/// Whether the window, or the window owning it, is in front.
pub(super) fn is_in_front(handle: HWND) -> bool {
    // SAFETY: reads of the foreground and of the owner chain.
    unsafe {
        let front = GetForegroundWindow();
        front == handle || GetAncestor(front, GA_ROOTOWNER) == handle
    }
}

/// When `frame` is on a screen of another scale than the window's and the
/// window follows scales itself, move it onto that screen (`work`) at its own
/// size and wait for its scale to follow, so its own resize for the new scale
/// lands before the final size.
fn follow_scale(handle: HWND, frame: ScreenRectangle, work: ScreenRectangle, dpi: u32) {
    // SAFETY: reads of the window's scale and its awareness of scales.
    let (current, follows) = unsafe {
        let awareness = GetAwarenessFromDpiAwarenessContext(GetWindowDpiAwarenessContext(handle));
        (
            GetDpiForWindow(handle),
            awareness == DPI_AWARENESS_PER_MONITOR_AWARE,
        )
    };
    if current == dpi || !follows {
        return;
    }
    let Some(outer) = outer_rect(handle) else {
        return;
    };
    let (left, top) = scale_move_origin(work, frame, outer.width(), outer.height());
    // SAFETY: moves the window without sizing, ordering or activating it.
    let moved = unsafe {
        SetWindowPos(
            handle,
            None,
            left,
            top,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER,
        )
    };
    if moved.is_err() {
        return;
    }
    let deadline = Instant::now() + scale_wait(handle);
    // SAFETY: reads of the window's scale.
    while unsafe { GetDpiForWindow(handle) } != dpi && Instant::now() < deadline {
        std::thread::sleep(SCALE_POLL);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FRONT_WAIT, wait_while};
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    #[test]
    fn the_wait_for_a_front_ends_with_the_front_or_its_time_and_costs_nothing_with_one() {
        let begun = Instant::now();
        wait_while(|| true, Duration::from_millis(60));
        assert!(begun.elapsed() >= Duration::from_millis(60), "no front at all");
        let asked = Cell::new(0);
        let none_for = |times: u32| {
            asked.set(0);
            wait_while(
                || {
                    asked.set(asked.get() + 1);
                    asked.get() <= times
                },
                Duration::from_secs(60),
            );
            asked.get()
        };
        assert_eq!(none_for(0), 1, "a front is there: asked once, no wait");
        assert_eq!(none_for(2), 3, "it came");
        assert_eq!(FRONT_WAIT, Duration::from_millis(250));
    }
}
