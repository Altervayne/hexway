//! Window-class registration, `HWND` creation and lifetime, per-monitor-v2 DPI
//! awareness, and the per-window Win32 operations (redraw invalidation, timers,
//! show). All `unsafe` and all windows-rs use stay within this module; the
//! layers above see only `Window`, `WindowHandle`, and `TimerId`.

// -- Std Imports --
use std::sync::OnceLock;
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::{HINSTANCE, HWND, RECT};
use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject, HBRUSH, InvalidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW,
    GetWindowRect, HWND_TOPMOST, IDC_ARROW, KillTimer, LoadCursorW, RegisterClassExW, SW_HIDE,
    SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WNDCLASSEXW, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::appbar::AppbarPlacement;
use super::message_loop::window_procedure;
use super::monitor::ScreenRectangle;
use super::reassert_budget::ReassertBudget;
use super::system_event::allow_taskbar_created;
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
    /// re-asserting the top-most band without activating it. The hub popup is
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

    /// The window's rectangle in physical screen pixels. For a borderless
    /// `WS_POPUP` the window rectangle and the client rectangle share an origin,
    /// so this doubles as the client's screen position for the hub's anchoring.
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

    /// Give this window the keyboard focus so its key messages arrive here. The
    /// hub is the one window that takes focus; the bars, being no-activate, never
    /// do.
    pub fn take_keyboard_focus(self) {
        // SAFETY: `self.window` is a valid handle owned by this thread.
        unsafe {
            let _ = SetFocus(Some(self.window));
        }
    }
}

// ##########
// # Window #
// ##########

/// Owns a created window and destroys it on `Drop`. Destroying the window emits
/// `WM_NCDESTROY`, which frees the per-window state.
pub struct Window {
    window: HWND,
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
    /// The hub popup needs this (unlike the bar's `show`, which stays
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
    /// The hub is built once and toggled with `show_activated`/`hide` rather than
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

/// Create the undecorated, no-activate, top-most tool-window bar at `placement`
/// (physical pixels). Top-most like the shell's own taskbar, so a dragged window
/// passes under it; the appbar steps it out of that band while a fullscreen
/// window is open. The window is shown separately via `Window::show`. It has no
/// redirection surface: it shows only what its composition visual holds, so a
/// translucent surface lets the desktop through, and it is shown only once its
/// surface has drawn a frame.
pub fn create_bar_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Bar,
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        w!("Hexway"),
        placement,
    )
}

/// Create the activatable, top-most tool-window popup at `placement` (physical
/// pixels) that backs the command hub. It reuses the bar's window class and
/// procedure; only the styles differ. Unlike the bar it drops `WS_EX_NOACTIVATE`
/// (the hub must take activation to receive keyboard input) and adds
/// `WS_EX_TOPMOST` (it floats over everything); it is deliberately NOT layered, so
/// it does not fight the DirectComposition target. It is shown via
/// `Window::show_activated`, and it NEVER registers an appbar: a popup reserves
/// no screen space, so its `WindowState.appbar` stays `None`. Like the bar it
/// has no redirection surface, a style that cannot be added after creation, so a
/// translucent surface stays possible.
pub fn create_popup_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Popup,
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        w!("Hexway Command Hub"),
        placement,
    )
}

/// Create the never-shown host window: the stable target for worker wakeups and
/// the owner of the app-wide timers, alive for as long as the app runs, and the
/// one window that acts on system broadcasts. It is a zero-size, no-activate tool
/// window at the origin, and it is top-level on purpose: a message-only
/// (`HWND_MESSAGE`) window never receives the system's broadcast messages.
pub fn create_host_window() -> Result<Window, Error> {
    let placement = ScreenRectangle {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let host = create_hexway_window(
        WindowRole::Host,
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        w!("Hexway Host"),
        placement,
    )?;
    allow_taskbar_created(host.window);
    Ok(host)
}

/// Create a borderless `WS_POPUP` of the shared Hexway class at `placement`
/// (physical pixels) with the given extended styles, and attach its per-window
/// state. Every Hexway window shares the one class and window procedure.
fn create_hexway_window(
    role: WindowRole,
    extended_style: WINDOW_EX_STYLE,
    title: PCWSTR,
    placement: ScreenRectangle,
) -> Result<Window, Error> {
    ensure_window_class()?;
    let instance = module_instance()?;

    // SAFETY: a valid class name and instance; `placement` supplies the bounds.
    // `lpParam` is null: per-window state is attached after creation so message
    // handlers that run during CreateWindowExW simply see "no state yet".
    let creation = unsafe {
        CreateWindowExW(
            extended_style,
            HEXWAY_WINDOW_CLASS_NAME,
            title,
            WS_POPUP,
            placement.left,
            placement.top,
            placement.right - placement.left,
            placement.bottom - placement.top,
            None,
            None,
            Some(instance),
            None,
        )
    };

    let window = creation.map_err(|_| Error::WindowCreationFailed(most_recent_error_code()))?;
    attach_window_state(window, role);
    Ok(Window { window })
}

// ################
// # Window state #
// ################

/// What a window is for, so the shared window procedure can tell them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WindowRole {
    Bar,
    Popup,
    /// The hidden host: the only window that acts on system broadcasts.
    Host,
}

/// Per-window data the window procedure needs, owned through `GWLP_USERDATA` and
/// freed at `WM_NCDESTROY`.
pub(super) struct WindowState {
    pub(super) role: WindowRole,
    pub(super) appbar: Option<AppbarPlacement>,
    /// Whether an appbar re-assert is already posted and not yet run, so a burst
    /// of layout notifications posts it once.
    pub(super) appbar_reassert_pending: bool,
    pub(super) appbar_reassert_budget: ReassertBudget,
    /// Whether a one-shot `WM_MOUSELEAVE` request is currently outstanding, so a
    /// stream of moves arms the tracking exactly once instead of every message.
    mouse_leave_armed: bool,
}

/// Allocate the per-window state and store its pointer in `GWLP_USERDATA`.
fn attach_window_state(window: HWND, role: WindowRole) {
    let state = Box::new(WindowState {
        role,
        appbar: None,
        appbar_reassert_pending: false,
        appbar_reassert_budget: ReassertBudget::default(),
        mouse_leave_armed: false,
    });
    let state_pointer = Box::into_raw(state);
    // SAFETY: a valid handle; we store the box pointer the procedure reads back.
    unsafe {
        SetWindowLongPtrW(window, GWLP_USERDATA, state_pointer as isize);
    }
}

/// Whether `window` is the hidden host.
pub(super) fn is_host_window(window: HWND) -> bool {
    window_state_mut(window).is_some_and(|state| state.role == WindowRole::Host)
}

/// Borrow the per-window state for a window, if it has been attached.
pub(super) fn window_state_mut(window: HWND) -> Option<&'static mut WindowState> {
    // SAFETY: `GWLP_USERDATA` holds the `Box<WindowState>` pointer from
    // `attach_window_state`, valid until `WM_NCDESTROY`. The UI thread is
    // single-threaded, so the borrow does not alias another live borrow.
    let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *mut WindowState;
    if pointer.is_null() {
        None
    } else {
        Some(unsafe { &mut *pointer })
    }
}

// #################
// # Mouse capture #
// #################

/// Take the mouse capture on a left press. Without it, a press whose release
/// lands off the bar never delivers `WM_LBUTTONUP` and the pressed state sticks.
pub(super) fn capture_mouse(window: HWND) {
    // SAFETY: a valid handle owned by this thread; capture is released on the
    // matching button-up.
    unsafe {
        SetCapture(window);
    }
}

/// Release the capture taken on press, on the matching left release.
pub(super) fn release_mouse_capture() {
    // SAFETY: releases this thread's mouse capture, if any is held.
    unsafe {
        let _ = ReleaseCapture();
    }
}

// ########################
// # Mouse-leave tracking #
// ########################

/// Arm the one-shot `WM_MOUSELEAVE` notification for `window`, unless it is
/// already outstanding. Win32 sends no leave message on its own; each
/// `TrackMouseEvent(TME_LEAVE)` request fires exactly once and disarms, so the
/// flag lets a stream of moves spend the syscall only when re-arming is needed.
pub(super) fn arm_mouse_leave_tracking(window: HWND) {
    let Some(state) = window_state_mut(window) else {
        return;
    };
    if state.mouse_leave_armed {
        return;
    }

    let mut tracking = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: window,
        dwHoverTime: 0,
    };
    // SAFETY: `tracking` is correctly sized and names this window; the request
    // registers a single pending leave notification.
    let requested = unsafe { TrackMouseEvent(&mut tracking) };
    state.mouse_leave_armed = requested.is_ok();
}

/// Clear the armed flag when the one-shot leave notification fires, so the next
/// move re-arms tracking.
pub(super) fn disarm_mouse_leave_tracking(window: HWND) {
    if let Some(state) = window_state_mut(window) {
        state.mouse_leave_armed = false;
    }
}

// ################
// # Window class #
// ################

const HEXWAY_WINDOW_CLASS_NAME: PCWSTR = w!("HexwayBarWindow");
static WINDOW_CLASS: OnceLock<Result<(), u32>> = OnceLock::new();

/// Register the window class once. Subsequent calls observe the cached result.
fn ensure_window_class() -> Result<(), Error> {
    match WINDOW_CLASS.get_or_init(register_window_class) {
        Ok(()) => Ok(()),
        Err(error_code) => Err(Error::WindowClassRegistrationFailed(*error_code)),
    }
}

fn register_window_class() -> Result<(), u32> {
    let instance = module_instance().map_err(|_| most_recent_error_code())?;
    // SAFETY: loading a standard system cursor; null name yields the default.
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default();
    // SAFETY: a stock object request; the handle is owned by the system.
    let background = HBRUSH(unsafe { GetStockObject(BLACK_BRUSH) }.0);

    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(window_procedure),
        hInstance: instance,
        hCursor: cursor,
        hbrBackground: background,
        lpszClassName: HEXWAY_WINDOW_CLASS_NAME,
        ..Default::default()
    };

    // SAFETY: `class` is fully initialized with a valid class name and procedure.
    let atom = unsafe { RegisterClassExW(&class) };
    if atom == 0 {
        return Err(most_recent_error_code());
    }
    Ok(())
}

fn module_instance() -> Result<HINSTANCE, Error> {
    // SAFETY: null module name returns the current process module handle.
    let module = unsafe { GetModuleHandleW(None) }
        .map_err(|_| Error::WindowCreationFailed(most_recent_error_code()))?;
    Ok(HINSTANCE(module.0))
}
