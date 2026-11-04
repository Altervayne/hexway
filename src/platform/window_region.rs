//! What part of a window takes the pointer, and where the pointer is. A
//! popped-out bar keeps its whole rectangle but takes the pointer only on the
//! rectangles its region names: the outermost row while it hides, its islands
//! while it shows, so a click between islands reaches the window under them.
//! The region decides hits only; it is no GPU state and costs nothing to
//! change. The pointer's place and buttons are read once at an event, never
//! watched; a screen tool moves the pointer for a keyboard nudge.

// -- Windows Imports --
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, HGDIOBJ, RGN_OR, SetWindowRgn};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

// -- Crate Imports --
use super::input::PhysicalPoint;
use super::monitor::ScreenRectangle;
use super::window::WindowHandle;

impl WindowHandle {
    /// Let only `parts`, in window pixels from its top left, take the
    /// pointer; the rest of the window lets it through to what lies under.
    pub fn set_hit_region(self, parts: &[ScreenRectangle]) {
        // SAFETY: regions made and combined here; a region the window takes is
        // owned by the system after, and deleted here only when it was not.
        unsafe {
            let combined = CreateRectRgn(0, 0, 0, 0);
            for part in parts {
                let piece = CreateRectRgn(part.left, part.top, part.right, part.bottom);
                CombineRgn(Some(combined), Some(combined), Some(piece), RGN_OR);
                let _ = DeleteObject(HGDIOBJ(piece.0));
            }
            if SetWindowRgn(self.hwnd(), Some(combined), false) == 0 {
                let _ = DeleteObject(HGDIOBJ(combined.0));
            }
        }
    }

    /// The whole window takes the pointer again.
    pub fn clear_hit_region(self) {
        // SAFETY: a valid window owned by this thread; no region to own.
        unsafe {
            SetWindowRgn(self.hwnd(), None, false);
        }
    }
}

/// Where the pointer is on the desktop, in physical pixels.
pub fn cursor_position() -> Option<PhysicalPoint> {
    let mut point = POINT::default();
    // SAFETY: an out point for the call.
    unsafe { GetCursorPos(&mut point) }.ok()?;
    Some(PhysicalPoint {
        x: point.x,
        y: point.y,
    })
}

/// Move the pointer to `point` on the desktop, in physical pixels. Returns
/// false when Windows refuses, as it does while another desktop is in front.
#[expect(dead_code, reason = "no screen tool nudges the pointer yet")]
pub fn set_cursor_position(point: PhysicalPoint) -> bool {
    // SAFETY: a plain request with two coordinates.
    unsafe { SetCursorPos(point.x, point.y) }.is_ok()
}

/// Whether a mouse button is held down now, whichever hand it is set for.
pub fn mouse_button_held() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
        .into_iter()
        // SAFETY: a plain query of one key's state; the high bit says held.
        .any(|button| unsafe { GetAsyncKeyState(i32::from(button.0)) } < 0)
}
