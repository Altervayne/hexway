//! The quiet acts a hive switch, a put back and a drag's rest make on other
//! processes' windows, for the arranger worker only: bring one back from
//! minimized, stack one directly behind another, minimize one, and maximize
//! the one in front again. None of them activates anything, and each checks
//! first that the handle is still the window it was. Nothing here raises a
//! window to the top: from a process not in front Windows takes that call
//! and does nothing, so a window comes forward by the ones over it going
//! behind it. Every call but the minimize waits for the window's thread,
//! which is why the UI thread never makes one.

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError, HWND};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, GetWindowPlacement, IsHungAppWindow, IsIconic, IsZoomed,
    SW_SHOWMAXIMIZED, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetWindowPlacement, SetWindowPos, ShowWindowAsync, WINDOWPLACEMENT, WS_EX_TOPMOST,
};

// -- Crate Imports --
use super::foreign_window::ForeignWindow;
use super::frame_bounds::visible_rect;
use super::window_arrangement::is_in_front;
use super::window_enumeration::screen_of;
use super::window_snapshot::{SavedPlacement, workspace_origin};
use crate::platform::monitor::enumerate_monitors;

/// What a quiet act did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuietOutcome {
    Done,
    /// The window refuses Hexway: it runs as administrator.
    Refused,
    /// The window is not responding; nothing was sent.
    Hung,
    /// The handle no longer names the window it did.
    Gone,
    /// It was asked to go behind a window that stays on top, which would
    /// keep it on top too: nothing moved.
    BehindOnTop,
}

/// Whether `window` can be acted on now, and its handle.
fn ready(window: ForeignWindow) -> Result<HWND, QuietOutcome> {
    if !window.is_alive() {
        return Err(QuietOutcome::Gone);
    }
    let handle = window.handle();
    // SAFETY: a read of the window manager's own record of the window.
    if unsafe { IsHungAppWindow(handle) }.as_bool() {
        return Err(QuietOutcome::Hung);
    }
    Ok(handle)
}

/// What a failed call means: a refusal, or the window went.
fn failure(window: ForeignWindow) -> QuietOutcome {
    // SAFETY: reads this thread's last error right after the failed call.
    if unsafe { GetLastError() } == ERROR_ACCESS_DENIED {
        QuietOutcome::Refused
    } else if window.is_alive() {
        QuietOutcome::Done
    } else {
        QuietOutcome::Gone
    }
}

/// Bring a minimized window back to its place without activating it,
/// through a round trip of its own placement.
pub fn restore_quietly(window: ForeignWindow) -> QuietOutcome {
    let handle = match ready(window) {
        Ok(handle) => handle,
        Err(outcome) => return outcome,
    };
    // SAFETY: a read of the window's state.
    if !unsafe { IsIconic(handle) }.as_bool() {
        return QuietOutcome::Done;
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
    match placed {
        Ok(()) => QuietOutcome::Done,
        Err(_) => failure(window),
    }
}

/// Put `window` directly behind `after`. Nothing moves when `after` is gone,
/// and nothing ever goes behind a window that stays on top: Windows would
/// make it stay on top for good.
pub fn stack_behind(window: ForeignWindow, after: ForeignWindow) -> QuietOutcome {
    let handle = match ready(window) {
        Ok(handle) => handle,
        Err(outcome) => return outcome,
    };
    if !after.is_alive() {
        return QuietOutcome::Done;
    }
    if stays_on_top(after.handle()) {
        return QuietOutcome::BehindOnTop;
    }
    // SAFETY: changes only the window's place in the z-order; neither moves,
    // sizes nor activates it.
    let stacked = unsafe {
        SetWindowPos(
            handle,
            Some(after.handle()),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
    match stacked {
        Ok(()) => QuietOutcome::Done,
        Err(_) => failure(window),
    }
}

/// Whether `handle` stays on top of every window that does not.
fn stays_on_top(handle: HWND) -> bool {
    // SAFETY: a read of the window's own style; nothing is sent.
    let extended = unsafe { GetWindowLongPtrW(handle, GWL_EXSTYLE) } as u32;
    extended & WS_EX_TOPMOST.0 != 0
}

/// Minimize `window` without activating the next one. Posted to the window,
/// so a hung app cannot hold the caller.
pub fn minimize_quietly(window: ForeignWindow) -> QuietOutcome {
    if !window.is_alive() {
        return QuietOutcome::Gone;
    }
    // SAFETY: posts the command to the window's own queue and returns.
    let posted = unsafe { ShowWindowAsync(window.handle(), SW_SHOWMINNOACTIVE) };
    if posted.as_bool() {
        QuietOutcome::Done
    } else {
        failure(window)
    }
}

/// Maximize `window` again, with the restored rectangle `saved` recorded,
/// when it is the window in front: no other window maximizes without being
/// activated. With `while_filling`, only while it still fills the work area
/// of its screen, as a window put back maximized out of front does until it
/// comes forward. `None` when it is not in front, or no longer fills: nothing
/// was done. A window already maximized is left as it is.
pub fn maximize_in_front(
    window: ForeignWindow,
    saved: &SavedPlacement,
    while_filling: bool,
) -> Option<QuietOutcome> {
    let handle = match ready(window) {
        Ok(handle) => handle,
        Err(outcome) => return Some(outcome),
    };
    if !is_in_front(handle) || (while_filling && !fills_its_screen(handle)) {
        return None;
    }
    // SAFETY: a read of the window's state.
    if unsafe { IsZoomed(handle) }.as_bool() {
        return Some(QuietOutcome::Done);
    }
    let record = saved.record(SW_SHOWMAXIMIZED.0 as u32, workspace_origin());
    // SAFETY: hands the window manager back the window's own record, shown
    // maximized; the window is already in front, so nothing else activates.
    match unsafe { SetWindowPlacement(handle, &record) } {
        Ok(()) => Some(QuietOutcome::Done),
        Err(_) => Some(failure(window)),
    }
}

/// Whether the window's visible frame is the work area of its screen.
fn fills_its_screen(handle: HWND) -> bool {
    let (Some(frame), Some(screen)) = (visible_rect(handle), screen_of(handle)) else {
        return false;
    };
    enumerate_monitors()
        .unwrap_or_default()
        .iter()
        .any(|monitor| {
            monitor.device_name.eq_ignore_ascii_case(&screen) && monitor.work_area == frame
        })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{QuietOutcome, stack_behind, stays_on_top};
    use crate::platform::foreign::foreign_window::ForeignWindow;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_EX_TOPMOST, WS_POPUP,
    };
    use windows::core::w;

    /// A never-shown window of this thread, destroyed on drop.
    struct HiddenWindow(HWND);

    impl HiddenWindow {
        fn new(on_top: bool) -> HiddenWindow {
            let extended = if on_top {
                WS_EX_TOPMOST
            } else {
                WINDOW_EX_STYLE(0)
            };
            // SAFETY: a popup of the system's static class, never shown,
            // owned by this thread and destroyed in `drop`.
            let window = unsafe {
                CreateWindowExW(
                    extended,
                    w!("STATIC"),
                    None,
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .expect("a hidden window");
            HiddenWindow(window)
        }

        fn foreign(&self) -> ForeignWindow {
            ForeignWindow::from_handle(self.0).expect("a window of this process")
        }
    }

    impl Drop for HiddenWindow {
        fn drop(&mut self) {
            // SAFETY: destroys the window `new` made on this thread.
            let _ = unsafe { DestroyWindow(self.0) };
        }
    }

    #[test]
    fn nothing_goes_behind_a_window_that_stays_on_top() {
        let on_top = HiddenWindow::new(true);
        let normal = HiddenWindow::new(false);
        let other = HiddenWindow::new(false);
        assert_eq!(
            stack_behind(normal.foreign(), on_top.foreign()),
            QuietOutcome::BehindOnTop
        );
        assert!(
            !stays_on_top(normal.0),
            "the window was not made to stay on top"
        );
        assert_eq!(
            stack_behind(normal.foreign(), other.foreign()),
            QuietOutcome::Done
        );
        assert!(!stays_on_top(normal.0));
    }
}
