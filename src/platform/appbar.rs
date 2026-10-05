//! Appbar registration via `SHAppBarMessage`: register the window, reserve
//! screen space on a docking edge, and release it on `Drop`. Re-asserting the
//! position when the system's appbar layout changes lives here too, driven by
//! the message loop.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS,
    APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};

// -- Crate Imports --
use crate::config::DockEdge;
use super::Error;
use super::message_loop::APPBAR_CALLBACK_MESSAGE;
use super::monitor::ScreenRectangle;
use super::window::{Window, window_state_mut};

// ####################
// # Stored placement #
// ####################

/// The docking edge and desired rectangle for a window's appbar, kept in the
/// per-window state so the position can be re-asserted on `ABN_POSCHANGED`.
#[derive(Clone, Copy)]
pub(super) struct AppbarPlacement {
    pub(super) edge: DockEdge,
    pub(super) desired: ScreenRectangle,
}

// ######################
// # Reservation (RAII) #
// ######################

/// A live appbar registration. Releases the reserved screen space (`ABM_REMOVE`)
/// on `Drop`, so drop it before the window it belongs to.
pub struct AppbarReservation {
    window: HWND,
}

impl Drop for AppbarReservation {
    fn drop(&mut self) {
        let mut data = APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            hWnd: self.window,
            ..Default::default()
        };
        // SAFETY: `data` is a correctly sized APPBARDATA naming this window.
        unsafe {
            SHAppBarMessage(ABM_REMOVE, &mut data);
        }
    }
}

impl AppbarReservation {
    /// Re-assert the reserved space with a new rectangle, for example after a
    /// per-monitor DPI change rescales the bar's thickness. Updates the stored
    /// placement and re-runs the query/set/move negotiation, returning the final
    /// reserved rectangle the system granted.
    pub fn reassert(&self, edge: DockEdge, placement: ScreenRectangle) -> ScreenRectangle {
        let stored = AppbarPlacement {
            edge,
            desired: placement,
        };
        if let Some(state) = window_state_mut(self.window) {
            state.appbar = Some(stored);
        }
        reposition_appbar(self.window, stored)
    }
}

/// Register `window` as an appbar and reserve screen space on `edge`, sized to
/// `placement`. The desired rectangle is negotiated against existing appbars.
pub fn reserve_appbar_space(
    window: &Window,
    edge: DockEdge,
    placement: ScreenRectangle,
) -> Result<AppbarReservation, Error> {
    let raw = window.handle().hwnd();

    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: raw,
        uCallbackMessage: APPBAR_CALLBACK_MESSAGE,
        ..Default::default()
    };
    // SAFETY: `data` names this window and the callback message; ABM_NEW
    // registers the appbar.
    let registered = unsafe { SHAppBarMessage(ABM_NEW, &mut data) };
    if registered == 0 {
        return Err(Error::AppbarRegistrationFailed);
    }

    let stored = AppbarPlacement {
        edge,
        desired: placement,
    };
    if let Some(state) = window_state_mut(raw) {
        state.appbar = Some(stored);
    }
    reposition_appbar(raw, stored);

    Ok(AppbarReservation { window: raw })
}

/// Run the query/set/move dance that reserves space and positions the window,
/// returning the final reserved rectangle.
pub(super) fn reposition_appbar(window: HWND, placement: AppbarPlacement) -> ScreenRectangle {
    let thickness = edge_thickness(placement.edge, placement.desired);

    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: window,
        uEdge: edge_to_appbar_edge(placement.edge),
        rc: rect_from(placement.desired),
        ..Default::default()
    };

    // SAFETY: a valid APPBARDATA. ABM_QUERYPOS adjusts `rc` to avoid other
    // appbars; we re-apply our thickness, then ABM_SETPOS commits the space.
    unsafe {
        SHAppBarMessage(ABM_QUERYPOS, &mut data);
    }
    apply_thickness(&mut data.rc, placement.edge, thickness);
    unsafe {
        SHAppBarMessage(ABM_SETPOS, &mut data);
    }

    let reserved = data.rc;
    // SAFETY: a valid window; move it to the reserved rectangle.
    unsafe {
        let _ = SetWindowPos(
            window,
            None,
            reserved.left,
            reserved.top,
            reserved.right - reserved.left,
            reserved.bottom - reserved.top,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }

    screen_rectangle_from(reserved)
}

// ###########
// # Helpers #
// ###########

fn edge_to_appbar_edge(edge: DockEdge) -> u32 {
    match edge {
        DockEdge::Left => ABE_LEFT,
        DockEdge::Top => ABE_TOP,
        DockEdge::Right => ABE_RIGHT,
        DockEdge::Bottom => ABE_BOTTOM,
    }
}

fn edge_thickness(edge: DockEdge, rectangle: ScreenRectangle) -> i32 {
    match edge {
        DockEdge::Top | DockEdge::Bottom => rectangle.bottom - rectangle.top,
        DockEdge::Left | DockEdge::Right => rectangle.right - rectangle.left,
    }
}

fn apply_thickness(rectangle: &mut RECT, edge: DockEdge, thickness: i32) {
    match edge {
        DockEdge::Top => rectangle.bottom = rectangle.top + thickness,
        DockEdge::Bottom => rectangle.top = rectangle.bottom - thickness,
        DockEdge::Left => rectangle.right = rectangle.left + thickness,
        DockEdge::Right => rectangle.left = rectangle.right - thickness,
    }
}

fn rect_from(rectangle: ScreenRectangle) -> RECT {
    RECT {
        left: rectangle.left,
        top: rectangle.top,
        right: rectangle.right,
        bottom: rectangle.bottom,
    }
}

fn screen_rectangle_from(rectangle: RECT) -> ScreenRectangle {
    ScreenRectangle {
        left: rectangle.left,
        top: rectangle.top,
        right: rectangle.right,
        bottom: rectangle.bottom,
    }
}
