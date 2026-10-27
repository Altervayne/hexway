//! `HWND` creation and lifetime, per-monitor-v2 DPI awareness, and the
//! per-window Win32 operations (redraw invalidation, timers, show). The layers
//! above see only `Window`, `WindowHandle`, and `TimerId`.

// -- Std Imports --
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    HWND_TOPMOST, KillTimer, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_NOZORDER, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};

// -- Crate Imports --
use super::monitor::ScreenRectangle;
use super::{Error, most_recent_error_code};

// #########################
// # Process DPI awareness #
// #########################

/// Opt the process into Per-Monitor-V2 DPI awareness. Must be called once at
/// startup, before any window is created.
pub fn enable_per_monitor_dpi_awareness() -> Result<(), Error> {
    // SAFETY: a process-global call with a valid awareness-context constant.
    let outcome =
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    outcome.map_err(|_| Error::DpiAwarenessConfigurationFailed(most_recent_error_code()))
}

// ##################
// # Timer identity #
// ##################

/// Identifies a window timer. Wraps the Win32 timer id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimerId(pub usize);

// #################
// # Physical size #
// #################

/// A window client size in physical pixels, delivered with a resize event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicalSize {
    pub width: u32,
    pub height: u32,
}

// #################
// # Window handle #
// #################

/// An opaque, copyable reference to a created window. The layers above pass it
/// around; only `platform` and the `render` boundary read the underlying `HWND`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct WindowHandle {
    window: HWND,
}

impl WindowHandle {
    pub(super) fn from_raw(window: HWND) -> Self {
        Self { window }
    }

    /// A token for tests of the layers above, naming no real window.
    #[cfg(test)]
    pub fn for_test(bits: isize) -> WindowHandle {
        Self::from_raw(HWND(bits as *mut core::ffi::c_void))
    }

    /// The underlying `HWND`. Restricted to the crate so only the `render`
    /// boundary (to bind a composition target) and `platform` itself call it.
    pub(crate) fn hwnd(self) -> HWND {
        self.window
    }

    /// Invalidate the whole window so it repaints on the next paint cycle.
    pub fn invalidate_all(self) {
        // SAFETY: `self.window` is a valid handle owned by this thread.
        unsafe {
            let _ = InvalidateRect(Some(self.window), None, true);
        }
    }

    /// The window's current effective DPI (the monitor it sits on, under
    /// Per-Monitor-V2 awareness); 96 == 100 % scale.
    pub fn dpi(self) -> u32 {
        // SAFETY: `self.window` is a valid handle owned by this thread.
        unsafe { GetDpiForWindow(self.window) }
    }

    /// Start (or restart) a repeating timer that posts `WM_TIMER` every `period`.
    pub fn start_interval_timer(self, timer: TimerId, period: Duration) -> Result<(), Error> {
        let milliseconds = period.as_millis() as u32;
        // SAFETY: `self.window` is a valid handle owned by this thread.
        let result = unsafe { SetTimer(Some(self.window), timer.0, milliseconds, None) };
        if result == 0 {
            return Err(Error::TimerRegistrationFailed(most_recent_error_code()));
        }
        Ok(())
    }

    /// Stop a timer started with `start_interval_timer`, discarding any tick
    /// still queued. Stopping a timer that is not running does nothing.
    pub fn stop_timer(self, timer: TimerId) {
        // SAFETY: `self.window` is a valid handle owned by this thread.
        unsafe {
            let _ = KillTimer(Some(self.window), timer.0);
        }
    }

    /// Reposition and resize the window to `bounds` (physical screen pixels),
    /// re-asserting the top-most band without activating it. The Start popup is
    /// placed fresh at each open; it is already shown by then, so activation is
    /// left alone (`SWP_NOACTIVATE`) and passing `HWND_TOPMOST` keeps a later
    /// foreground change from burying it.
    pub fn move_to(self, bounds: ScreenRectangle) {
        // SAFETY: `self.window` is a valid handle owned by this thread; the call
        // only moves the window and re-asserts its z-order band.
        unsafe {
            let _ = SetWindowPos(
                self.window,
                Some(HWND_TOPMOST),
                bounds.left,
                bounds.top,
                bounds.width(),
                bounds.height(),
                SWP_NOACTIVATE,
            );
        }
    }

    /// Move the window's top-left to `(left, top)` (physical screen pixels),
    /// keeping its size and its place in the z-order, without activating it:
    /// the dragged tile following the pointer.
    pub fn move_origin(self, left: i32, top: i32) {
        // SAFETY: `self.window` is a valid handle owned by this thread; the call
        // only moves it.
        unsafe {
            let _ = SetWindowPos(
                self.window,
                None,
                left,
                top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// The window's rectangle in physical screen pixels. For a borderless
    /// `WS_POPUP` the window rectangle and the client rectangle share an origin,
    /// so this doubles as the client's screen position for Start's anchoring.
    pub fn screen_bounds(self) -> ScreenRectangle {
        let mut rectangle = RECT::default();
        // SAFETY: `self.window` is a valid handle owned by this thread; the
        // out-param receives the window rectangle in screen coordinates.
        unsafe {
            let _ = GetWindowRect(self.window, &mut rectangle);
        }
        ScreenRectangle {
            left: rectangle.left,
            top: rectangle.top,
            right: rectangle.right,
            bottom: rectangle.bottom,
        }
    }

    /// Give this window the keyboard focus so its key messages arrive here.
    /// Start is the one window that takes focus; the bars, being no-activate,
    /// never do.
    pub fn take_keyboard_focus(self) {
        // SAFETY: `self.window` is a valid handle owned by this thread.
        unsafe {
            let _ = SetFocus(Some(self.window));
        }
    }

    /// Let this window take activation, or never: a window that never takes
    /// it leaves the focus where it is when clicked, and is never the window
    /// Windows activates next when the one in front closes. Windows reads the
    /// style at each activation, so the change holds at once.
    pub fn set_activatable(self, activatable: bool) {
        self.set_extended_style(WS_EX_NOACTIVATE.0, !activatable);
    }

    /// Let clicks pass through this layered window to whatever lies below,
    /// or take them again: a window on its way out is dead to the pointer.
    pub fn set_click_through(self, through: bool) {
        self.set_extended_style(WS_EX_TRANSPARENT.0, through);
    }

    /// Turn the extended style `flag` on or off.
    fn set_extended_style(self, flag: u32, on: bool) {
        let flag = flag as isize;
        // SAFETY: reads and writes this thread's own window's extended style.
        unsafe {
            let style = GetWindowLongPtrW(self.window, GWL_EXSTYLE);
            let wanted = if on { style | flag } else { style & !flag };
            if wanted != style {
                SetWindowLongPtrW(self.window, GWL_EXSTYLE, wanted);
            }
        }
    }

    /// Whether this window is the foreground window: the system granted it
    /// activation.
    pub fn is_foreground(self) -> bool {
        // SAFETY: a parameterless query.
        unsafe { GetForegroundWindow() == self.window }
    }

    /// Move and size this window to `bounds` (physical screen pixels) directly
    /// beneath `above` in the z-order, without activating it. Both are top-most,
    /// so it stays in the top-most band.
    pub fn place_beneath(self, above: WindowHandle, bounds: ScreenRectangle) {
        // SAFETY: both are valid windows owned by this thread; the call only
        // moves this one and sets its place in the z-order.
        unsafe {
            let _ = SetWindowPos(
                self.window,
                Some(above.window),
                bounds.left,
                bounds.top,
                bounds.width(),
                bounds.height(),
                SWP_NOACTIVATE,
            );
        }
    }
}

// ##########
// # Window #
// ##########

/// Owns a created window and destroys it on `Drop`. Destroying the window emits
/// `WM_NCDESTROY`, which frees the per-window state.
pub struct Window {
    pub(super) window: HWND,
}

impl Window {
    /// A copyable handle to this window for the layers above.
    pub fn handle(&self) -> WindowHandle {
        WindowHandle::from_raw(self.window)
    }

    /// Make the window visible without activating it (a bar never steals focus).
    pub fn show(&self) {
        // SAFETY: `self.window` is a valid handle owned by this thread.
        unsafe {
            let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
        }
    }

    /// Make the window visible and bring it to the foreground, taking activation.
    /// The Start popup needs this (unlike the bar's `show`, which stays
    /// unactivated) so that it receives keyboard input, and so that a click
    /// outside it deactivates it and drives its own dismissal.
    pub fn show_activated(&self) {
        // SAFETY: `self.window` is a valid handle owned by this thread.
        unsafe {
            let _ = ShowWindow(self.window, SW_SHOW);
            let _ = SetForegroundWindow(self.window);
        }
    }

    /// Hide the window without destroying it, so it can be shown again cheaply.
    /// Start is built once and toggled with `show_activated`/`hide` rather than
    /// rebuilt on every open, matching the performance-first posture.
    pub fn hide(&self) {
        // SAFETY: `self.window` is a valid handle owned by this thread.
        unsafe {
            let _ = ShowWindow(self.window, SW_HIDE);
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: `self.window` is a valid handle owned by this thread.
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}
