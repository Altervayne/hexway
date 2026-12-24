//! The per-window state the window procedure keeps behind `GWLP_USERDATA`: the
//! window's role, its appbar placement and re-assert budget, and the mouse
//! capture and leave tracking.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    GWLP_USERDATA, GetWindowLongPtrW, GetWindowThreadProcessId, SetWindowLongPtrW,
};

// -- Crate Imports --
use super::appbar::AppbarPlacement;
use super::foreign::class_of;
use super::mouse_activation::follow_hover;
use super::window_class::HEXWAY_WINDOW_CLASS;
use super::reassert_budget::ReassertBudget;
use super::window_frame::CaptionHitMap;
use super::window_roles::WindowRole;

// ################
// # Window state #
// ################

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
    /// The same for `WM_NCMOUSELEAVE`, over the settings window's caption.
    pub(super) nonclient_leave_armed: bool,
    /// Where the settings window's caption and its buttons sit, and its
    /// smallest size in DIPs: set by the app after each layout.
    pub(super) caption: Option<CaptionHitMap>,
    pub(super) minimum_size: Option<(u32, u32)>,
    /// The window keeps its minimum size: it neither resizes nor maximizes.
    pub(super) fixed_size: bool,
    /// While set, every key reaches the window as a raw chord and none
    /// types, opens a menu or closes it: a shortcut being recorded.
    pub(super) key_capture: bool,
    /// While set, the window's region is changing, which moves nothing: the
    /// shell is not told the window moved.
    pub(super) region_changing: bool,
    /// Whether a bar sits below other windows for a fullscreen window on its
    /// screen.
    pub(super) stepped_aside: bool,
    /// Whether the last check of a bar's place found it below an ordinary
    /// window, so the line about it is said once until it is found in the
    /// band again.
    pub(super) band_buried_said: bool,
}

/// Allocate the per-window state and store its pointer in `GWLP_USERDATA`.
pub(super) fn attach_window_state(window: HWND, role: WindowRole) {
    let state = Box::new(WindowState {
        role,
        appbar: None,
        appbar_reassert_pending: false,
        appbar_reassert_budget: ReassertBudget::default(),
        mouse_leave_armed: false,
        nonclient_leave_armed: false,
        caption: None,
        minimum_size: None,
        fixed_size: false,
        key_capture: false,
        region_changing: false,
        stepped_aside: false,
        band_buried_said: false,
    });
    let state_pointer = Box::into_raw(state);
    // SAFETY: a valid handle; we store the box pointer the procedure reads back.
    unsafe {
        SetWindowLongPtrW(window, GWLP_USERDATA, state_pointer as isize);
    }
}

/// Reclaim the per-window state box installed at creation.
pub(super) fn free_window_state(window: HWND) {
    // SAFETY: `GWLP_USERDATA` holds the `Box<WindowState>` pointer set in
    // `attach_window_state`; reclaim it exactly once, at end of life.
    let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *mut WindowState;
    if !pointer.is_null() {
        unsafe {
            drop(Box::from_raw(pointer));
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        }
    }
}

/// Whether `window` is the hidden host.
pub(super) fn is_host_window(window: HWND) -> bool {
    window_role(window) == Some(WindowRole::Host)
}

/// What `window` is for, once its state is attached.
pub(super) fn window_role(window: HWND) -> Option<WindowRole> {
    window_state_mut(window).map(|state| state.role)
}

/// What `window` is for when it is any window at all: one of this thread's
/// windows of Hexway's class, whose state is then read; `None` for another
/// thread's window or one of another class, such as an input method's.
pub(super) fn hexway_role(window: HWND) -> Option<WindowRole> {
    // SAFETY: plain queries; the handle may be any process's window.
    let ours = unsafe { GetWindowThreadProcessId(window, None) == GetCurrentThreadId() };
    (ours && class_of(window) == HEXWAY_WINDOW_CLASS).then(|| window_role(window)).flatten()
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
    // The first move in: a bar arms with a shell surface in front, and drops
    // a stale arm with none.
    if window_state_mut(window).is_some_and(|state| !state.mouse_leave_armed) {
        follow_hover(window);
    }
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
