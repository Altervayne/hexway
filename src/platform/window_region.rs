//! What part of a window shows and takes the pointer, and where the pointer is.
//! A popped-out bar keeps its whole rectangle but takes the pointer only on the
//! rectangles its region names: the outermost row while it hides, its islands
//! while it shows, so a click between islands reaches the window under them.
//! The region cuts what the window shows too, composited content with it, so it
//! must hold all that is drawn; it is no GPU state and repaints nothing. The
//! pointer's place and buttons are read once at an event, never watched; a
//! screen tool moves the pointer for a keyboard nudge.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, HGDIOBJ, HRGN, RGN_OR, SetWindowRgn};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

// -- Crate Imports --
use super::input::PhysicalPoint;
use super::monitor::ScreenRectangle;
use super::window::WindowHandle;
use super::window_state::window_state_mut;

impl WindowHandle {
    /// Let only `parts`, in window pixels from its top left, take the
    /// pointer; the rest of the window lets it through to what lies under, and
    /// shows nothing.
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
            if !change_region(self.hwnd(), Some(combined)) {
                let _ = DeleteObject(HGDIOBJ(combined.0));
            }
        }
    }

    /// The whole window takes the pointer again.
    pub fn clear_hit_region(self) {
        change_region(self.hwnd(), None);
    }
}

/// Give `window`, one of this thread's, `region`, or its whole rectangle.
/// Windows reports the change inside the call as if the window had moved, so
/// the window is marked for as long as the call runs. Returns whether the
/// window took it.
fn change_region(window: HWND, region: Option<HRGN>) -> bool {
    let mark = |changing: bool| {
        if let Some(state) = window_state_mut(window) {
            state.region_changing = changing;
        }
    };
    mark(true);
    // SAFETY: a valid window owned by this thread; no borrow of its state is
    // held while the call sends its messages.
    let taken = unsafe { SetWindowRgn(window, region, false) } != 0;
    mark(false);
    taken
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    #[test]
    fn every_region_change_is_marked_while_it_runs_and_the_shell_is_not_told_of_it() {
        let own = include_str!("window_region.rs").split("#[cfg(test)]").next().expect("the code above the tests");
        assert_eq!(own.matches("SetWindowRgn(").count(), 1, "one way to set a region");
        let steps = ["mark(true);", "SetWindowRgn(window, region, false)", "mark(false);"].map(|step| own.find(step));
        assert!(steps.iter().all(Option::is_some) && steps.is_sorted(), "{steps:?}");
        let appbar = include_str!("appbar.rs");
        let report = &appbar[appbar.find("fn report_appbar_moved(").expect("the report")..];
        let (tells, sends) = (report.find("!state.region_changing"), report.find("ABM_WINDOWPOSCHANGED"));
        assert!(tells.is_some() && tells < sends, "asked before the shell is told");
    }
}
