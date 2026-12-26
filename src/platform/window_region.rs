//! What part of a window shows and takes the pointer, and where the pointer is.
//! A popped-out bar keeps its whole rectangle but takes the pointer only on the
//! rectangles its region names: the outermost row while it hides, its islands
//! while it shows, so a click between islands reaches the window under them.
//! The region cuts what the window shows too, composited content with it, so it
//! must hold all that is drawn; it is no GPU state and repaints nothing. The
//! pointer's place and buttons are read once at an event, never watched, but
//! for a pointer between two of a dock's grown icons, which no event tells of; a
//! screen tool moves the pointer for a keyboard nudge.

// -- Std Imports --
use std::cell::Cell;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, HGDIOBJ, HRGN, RGN_OR, SetWindowRgn};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON, VK_XBUTTON1, VK_XBUTTON2,
};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos, WindowFromPoint};

// -- Crate Imports --
use super::input::PhysicalPoint;
use super::monitor::ScreenRectangle;
use super::window::WindowHandle;
use super::window_state::{arm_mouse_leave_tracking, window_state_mut};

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

impl WindowHandle {
    /// Whether this window is what the pointer meets at `point` of the
    /// desktop: not where its region is cut away, nor under another window.
    pub fn is_under(self, point: PhysicalPoint) -> bool {
        // SAFETY: a query by value; the handle is only compared.
        unsafe { WindowFromPoint(POINT { x: point.x, y: point.y }) == self.hwnd() }
    }

    /// Be told when the pointer leaves, though no move over the window came to
    /// ask for it: the window's region grew under a still pointer.
    pub fn hear_leave(self) {
        arm_mouse_leave_tracking(self.hwnd());
    }
}

/// Move the pointer to `point` on the desktop, in physical pixels. Returns
/// false when Windows refuses, as it does while another desktop is in front.
pub fn set_cursor_position(point: PhysicalPoint) -> bool {
    // SAFETY: a plain request with two coordinates.
    unsafe { SetCursorPos(point.x, point.y) }.is_ok()
}

thread_local! {
    /// The presses of any button that looks on this thread found, and how many
    /// `buttons_since_look` had told of. Windows tells each press to one look
    /// alone, so every look counts it for the others.
    static PRESSES: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
}

/// Every mouse button now, the two on its side last, with a press since the
/// last look counted.
fn look_at_buttons() -> [i16; 5] {
    let states = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2]
        // SAFETY: a plain query of one key's state; the high bit says held and
        // the low one pressed since the last query.
        .map(|button| unsafe { GetAsyncKeyState(i32::from(button.0)) });
    let (counted, told) = PRESSES.get();
    PRESSES.set((counted.wrapping_add(new_presses(states)), told));
    states
}

/// How many buttons went down since the look before the one that read `states`.
fn new_presses(states: [i16; 5]) -> u32 {
    states.iter().filter(|state| **state & 1 != 0).count() as u32
}

/// Whether a mouse button is held down now, whichever hand it is set for.
pub fn mouse_button_held() -> bool {
    look_at_buttons()[..3].iter().any(|state| *state < 0)
}

/// Whether any mouse button, the two on its side included, is held now, and
/// whether one is or went down since the last call: a click shorter than the
/// time between two looks still counts.
pub fn buttons_since_look() -> (bool, bool) {
    let held = look_at_buttons().iter().any(|state| *state < 0);
    let (counted, told) = PRESSES.get();
    PRESSES.set((counted, counted));
    (held, held || counted != told)
}

/// A number that grows with every press of a mouse button, wherever it lands:
/// one read later that differs says a button went down in between.
pub fn button_presses() -> u32 {
    look_at_buttons();
    PRESSES.get().0
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::new_presses;
    use crate::platform::{WindowHandle, cursor_position};

    #[test]
    fn a_press_counts_once_and_a_button_held_since_before_does_not() {
        assert_eq!(new_presses([0, i16::MIN, 0, 0, 0]), 0, "held");
        assert_eq!(new_presses([1, i16::MIN | 1, 0, 0, 1]), 3, "gone up again, still down, one on the side");
    }

    #[test]
    fn a_window_is_under_a_point_only_when_windows_names_it_there() {
        // No window of the desktop has this handle.
        let none = WindowHandle::for_test(0x7FFF_FFF1);
        assert!(cursor_position().is_none_or(|point| !none.is_under(point)));
        let own = include_str!("window_region.rs").split("#[cfg(test)]").next().expect("the code above the tests");
        let is_under = &own[own.find("pub fn is_under(").expect("the question")..];
        let is_under = &is_under[..is_under.find("\n    }\n").expect("its end")];
        assert!(is_under.contains("WindowFromPoint(POINT { x: point.x, y: point.y }) == self.hwnd()"), "{is_under}");
    }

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
