//! The pointer's shape over Hexway's windows. Windows asks with
//! `WM_SETCURSOR` whenever the pointer moves over a window that holds no
//! capture; over the client area the handler says which shape the point
//! wants, and the I-beam is set here. A screen tool's overlay shows the cross
//! wherever the handler wants no I-beam. The arrow, and every non-client part
//! (a frame's resize edges, a caption), keep the default processing, which
//! sets the window class's arrow or the edge's own shape.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, HTCLIENT, IDC_CROSS, IDC_IBEAM, LoadCursorW, SetCursor};

// -- Crate Imports --
use super::super::message_loop::with_current_handler;
use super::super::window::WindowHandle;
use super::super::window_roles::WindowRole;
use super::super::window_state::window_role;
use super::{PhysicalPoint, PointerShape};

/// Answer `WM_SETCURSOR` for `window`: `Some` once the I-beam or the cross is
/// set, `None` to leave the default processing to set the shape.
pub(in crate::platform) fn answer_set_cursor(window: HWND, lparam: LPARAM) -> Option<LRESULT> {
    if (lparam.0 & 0xFFFF) as u32 != HTCLIENT {
        return None;
    }
    let position = pointer_in_client(window)?;
    let mut shape = PointerShape::Arrow;
    with_current_handler(|handler| shape = handler.pointer_shape(WindowHandle::from_raw(window), position));
    let cursor = if shape == PointerShape::Text {
        IDC_IBEAM
    } else if window_role(window) == Some(WindowRole::Overlay) {
        IDC_CROSS
    } else {
        return None;
    };
    // SAFETY: a shared system cursor, which is never destroyed.
    let loaded = unsafe { LoadCursorW(None, cursor) }.ok()?;
    // SAFETY: sets this thread's cursor to a live shared cursor.
    unsafe {
        SetCursor(Some(loaded));
    }
    Some(LRESULT(1))
}

/// Where the pointer is now, in `window`'s client pixels.
fn pointer_in_client(window: HWND) -> Option<PhysicalPoint> {
    let mut point = POINT::default();
    // SAFETY: the point is ours, and the window is a live one of this thread.
    unsafe {
        GetCursorPos(&mut point).ok()?;
        ScreenToClient(window, &mut point).ok().ok()?;
    }
    Some(PhysicalPoint { x: point.x, y: point.y })
}
