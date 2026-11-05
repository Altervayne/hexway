//! The windows on the desktop at the moment of a freeze, for a capture to say
//! which window, and which part of it, lies under a point. Top-level windows
//! come top of the z-order first, by the window list's rule (visible app
//! windows; the shell's desktop and Hexway's own surfaces are out), with
//! cloaked and minimized ones left out as well, since they show nothing.
//! Each carries its visible frame, whether it lets itself be captured, and
//! the rectangles of its visible child windows, capped. Every read is local:
//! nothing is sent to a window, so a hung app cannot hold the caller.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, IsWindowVisible};
use windows::core::BOOL;

// -- Crate Imports --
use super::foreign_window::{ForeignWindow, is_cloaked};
use super::frame_bounds::{outer_rect, visible_rect};
use super::window_enumeration::tracked_handles;
use crate::platform::monitor::ScreenRectangle;

/// The most child rectangles read from one window.
const MAXIMUM_CHILDREN: usize = 256;
/// The most child windows looked at in one window, shown or not, so a window
/// with a huge hidden tree is still read in bounded time.
const MAXIMUM_LOOKED_AT: usize = MAXIMUM_CHILDREN * 8;

/// One top-level window at the freeze, in physical desktop pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowHit {
    /// The window's handle bits, to tell windows apart.
    pub bits: isize,
    /// The frame DWM draws, without the invisible resize borders.
    pub frame: ScreenRectangle,
    /// The visible child windows' rectangles, as the window manager keeps
    /// them. They can reach past the frame.
    pub children: Vec<ScreenRectangle>,
    /// False when the window asks not to be captured.
    pub capturable: bool,
    /// The title, as the window manager keeps it: read without a message to
    /// the window.
    pub title: String,
}

/// Every window on the desktop now, topmost first.
pub fn windows_at_freeze() -> Vec<WindowHit> {
    tracked_handles().into_iter().filter_map(read_hit).collect()
}

fn read_hit(bits: isize) -> Option<WindowHit> {
    let handle = HWND(bits as *mut core::ffi::c_void);
    let window = ForeignWindow::from_handle(handle)?;
    if is_cloaked(handle) || window.is_minimized() {
        return None;
    }
    let frame = visible_rect(handle).filter(|frame| !is_empty(*frame))?;
    Some(WindowHit { bits, frame, children: child_rectangles(handle), capturable: window.allows_capture(), title: window.title() })
}

fn is_empty(rectangle: ScreenRectangle) -> bool {
    rectangle.width() <= 0 || rectangle.height() <= 0
}

/// What an enumeration of one window's children has gathered.
#[derive(Default)]
struct Gathered {
    rectangles: Vec<ScreenRectangle>,
    looked_at: usize,
}

impl Gathered {
    /// Take in a child: kept when it is visible and not empty. Returns
    /// whether the enumeration should go on.
    fn take(&mut self, visible: bool, rectangle: Option<ScreenRectangle>) -> bool {
        self.looked_at += 1;
        if let Some(rectangle) = rectangle.filter(|rectangle| visible && !is_empty(*rectangle)) {
            self.rectangles.push(rectangle);
        }
        self.rectangles.len() < MAXIMUM_CHILDREN && self.looked_at < MAXIMUM_LOOKED_AT
    }
}

/// The rectangles of `parent`'s visible descendants.
fn child_rectangles(parent: HWND) -> Vec<ScreenRectangle> {
    let mut gathered = Gathered::default();
    // SAFETY: the callback receives the address of `gathered` for the length
    // of the call and only reads window state and pushes into it. Nothing is
    // sent to any window.
    unsafe {
        let _ = EnumChildWindows(Some(parent), Some(receive_child), LPARAM(&mut gathered as *mut Gathered as isize));
    }
    gathered.rectangles
}

unsafe extern "system" fn receive_child(window: HWND, context: LPARAM) -> BOOL {
    // SAFETY: `context` is the `Gathered` `child_rectangles` lent for this call.
    let gathered = unsafe { &mut *(context.0 as *mut Gathered) };
    // SAFETY: reads the window's visibility on any handle.
    let visible = unsafe { IsWindowVisible(window) }.as_bool();
    BOOL::from(gathered.take(visible, outer_rect(window)))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Gathered, MAXIMUM_CHILDREN, MAXIMUM_LOOKED_AT};
    use crate::platform::ScreenRectangle;

    fn rect(right: i32, bottom: i32) -> Option<ScreenRectangle> {
        Some(ScreenRectangle { left: 0, top: 0, right, bottom })
    }

    #[test]
    fn only_visible_children_with_an_area_are_kept() {
        let mut gathered = Gathered::default();
        assert!(gathered.take(true, rect(10, 10)));
        assert!(gathered.take(false, rect(10, 10)), "hidden: skipped, enumeration goes on");
        assert!(gathered.take(true, rect(0, 10)));
        assert!(gathered.take(true, rect(10, -1)));
        assert!(gathered.take(true, None), "unreadable");
        assert_eq!(gathered.rectangles.len(), 1);
    }

    #[test]
    fn the_enumeration_stops_at_the_cap_of_kept_rectangles() {
        let mut gathered = Gathered::default();
        let mut goes_on = true;
        for _ in 0..MAXIMUM_CHILDREN {
            assert!(goes_on);
            goes_on = gathered.take(true, rect(5, 5));
        }
        assert!(!goes_on);
        assert_eq!(gathered.rectangles.len(), MAXIMUM_CHILDREN);
    }

    #[test]
    fn a_window_of_hidden_children_is_looked_at_only_so_far() {
        let mut gathered = Gathered::default();
        let mut looked = 0;
        while gathered.take(false, rect(5, 5)) {
            looked += 1;
        }
        assert_eq!(looked + 1, MAXIMUM_LOOKED_AT);
        assert!(gathered.rectangles.is_empty());
    }
}
