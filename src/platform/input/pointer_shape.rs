//! The pointer's shape over Hexway's windows. Windows asks with
//! `WM_SETCURSOR` whenever the pointer moves over a window, and again during
//! a drag, when the window holds the capture; over the client area the
//! handler says which shape the point wants, and every shape but the arrow is
//! set here. The arrow, and every non-client part (a frame's resize edges, a
//! caption), keep the default processing, which sets the window class's arrow
//! or the edge's own shape.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, HTCLIENT, IDC_CROSS, IDC_IBEAM, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE,
    LoadCursorW, SetCursor,
};
use windows::core::PCWSTR;

// -- Crate Imports --
use super::super::message_loop::with_current_handler;
use super::super::window::WindowHandle;
use super::{PhysicalPoint, PointerShape};

/// The system cursor `shape` shows, none for the arrow.
fn system_cursor(shape: PointerShape) -> Option<PCWSTR> {
    match shape {
        PointerShape::Arrow => None,
        PointerShape::Text => Some(IDC_IBEAM),
        PointerShape::Cross => Some(IDC_CROSS),
        PointerShape::Move => Some(IDC_SIZEALL),
        PointerShape::ResizeHorizontal => Some(IDC_SIZEWE),
        PointerShape::ResizeVertical => Some(IDC_SIZENS),
        PointerShape::ResizeNwSe => Some(IDC_SIZENWSE),
        PointerShape::ResizeNeSw => Some(IDC_SIZENESW),
    }
}

/// Answer `WM_SETCURSOR` for `window`: `Some` once the shape is set, `None`
/// to leave the default processing to set the arrow.
pub(in crate::platform) fn answer_set_cursor(window: HWND, lparam: LPARAM) -> Option<LRESULT> {
    if (lparam.0 & 0xFFFF) as u32 != HTCLIENT {
        return None;
    }
    let position = pointer_in_client(window)?;
    let mut shape = PointerShape::Arrow;
    with_current_handler(|handler| shape = handler.pointer_shape(WindowHandle::from_raw(window), position));
    let cursor = system_cursor(shape)?;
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PointerShape, system_cursor};

    #[test]
    fn every_shape_but_the_arrow_has_its_own_system_cursor() {
        let shapes = [
            PointerShape::Text,
            PointerShape::Cross,
            PointerShape::Move,
            PointerShape::ResizeHorizontal,
            PointerShape::ResizeVertical,
            PointerShape::ResizeNwSe,
            PointerShape::ResizeNeSw,
        ];
        let ids: Vec<usize> = shapes.iter().map(|shape| system_cursor(*shape).expect("a cursor").0 as usize).collect();
        for (index, id) in ids.iter().enumerate() {
            assert!(!ids[..index].contains(id), "{:?} repeats a cursor", shapes[index]);
        }
        assert!(system_cursor(PointerShape::Arrow).is_none(), "the arrow is the class's");
    }
}
