//! A bar that pops out stays an appbar but reserves nothing: it releases its
//! band and registers as its edge's auto-hide bar, so the shell knows the
//! edge is taken and keeps its own auto-hide off it, and well-behaved apps
//! keep a maximized window's last row clear for it. The window keeps its
//! place over the band and never resizes. An edge the Windows taskbar holds,
//! shown or auto-hidden, is refused, and so is a slot another live window
//! holds; a slot left by a Hexway that ended without releasing it names a
//! dead window and counts as free. The Windows taskbar Hexway hides keeps
//! its edge's slot, so that edge stays refused while it is hidden.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETAUTOHIDEBAREX, ABM_SETAUTOHIDEBAREX,
    APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IsWindow, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
};

// -- Crate Imports --
use super::appbar::AppbarReservation;
use super::appbar_negotiation::{
    RepositionMode, register_appbar, reposition_appbar, unregister_appbar,
};
use super::monitor::ScreenRectangle;
use super::taskbar::windows_taskbar_edges;
use super::window_state::window_state_mut;
use crate::config::DockEdge;

/// Why a bar stays visible on its edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopOutRefusal {
    /// The Windows taskbar is on that edge.
    WindowsTaskbar,
    /// Another app's bar hides on that edge.
    SlotTaken,
    /// The shell would not take it.
    Refused,
}

impl AppbarReservation {
    /// Release the band and hide on `edge` of the screen `monitor`, the window
    /// placed at `placement` over the band. A bar already hiding there only
    /// moves; one hiding on another edge or screen gives that slot back first.
    pub fn pop_out(
        &self,
        edge: DockEdge,
        placement: ScreenRectangle,
        monitor: ScreenRectangle,
    ) -> Result<(), PopOutRefusal> {
        let window = self.window;
        let stored = window_state_mut(window).and_then(|state| state.appbar);
        let Some(mut stored) = stored else {
            return Err(PopOutRefusal::Refused);
        };
        let same_slot = stored.auto_hide == Some(monitor) && stored.edge == edge;
        if !same_slot {
            if windows_taskbar_edges(monitor).contains(&edge) {
                return Err(PopOutRefusal::WindowsTaskbar);
            }
            if slot_taken(window, edge, monitor) {
                return Err(PopOutRefusal::SlotTaken);
            }
            if let Some(old) = stored.auto_hide {
                set_auto_hide(window, stored.edge, old, false);
            } else {
                // A removal and a new registration give the band back.
                unregister_appbar(window);
                register_appbar(window);
            }
            if !set_auto_hide(window, edge, monitor, true) {
                stored.auto_hide = None;
                stored.edge = edge;
                stored.desired = placement;
                stored.granted = None;
                store(window, stored);
                reposition_appbar(window, stored, RepositionMode::Forced);
                return Err(PopOutRefusal::Refused);
            }
        }
        stored.edge = edge;
        stored.desired = placement;
        stored.granted = None;
        stored.auto_hide = Some(monitor);
        store(window, stored);
        // SAFETY: a valid window owned by this thread; it moves over its band.
        unsafe {
            let _ = SetWindowPos(
                window,
                None,
                placement.left,
                placement.top,
                placement.width(),
                placement.height(),
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        Ok(())
    }

    /// Stop hiding and reserve the band on `edge` again at `placement`,
    /// returning the rectangle the shell granted.
    pub fn stay_out(&self, edge: DockEdge, placement: ScreenRectangle) -> ScreenRectangle {
        if let Some(mut stored) = window_state_mut(self.window).and_then(|state| state.appbar) {
            if let Some(monitor) = stored.auto_hide.take() {
                set_auto_hide(self.window, stored.edge, monitor, false);
            }
            store(self.window, stored);
        }
        self.reassert(edge, placement)
    }

    /// Whether the bar hides on its edge rather than reserving its band.
    pub fn is_popped_out(&self) -> bool {
        window_state_mut(self.window)
            .and_then(|state| state.appbar)
            .is_some_and(|placement| placement.auto_hide.is_some())
    }
}

/// Give the edge's slot back before the registration goes.
pub(super) fn release_auto_hide(window: HWND) {
    let stored = window_state_mut(window).and_then(|state| state.appbar);
    if let Some(placement) = stored {
        if let Some(monitor) = placement.auto_hide {
            set_auto_hide(window, placement.edge, monitor, false);
        }
    }
}

fn store(window: HWND, placement: super::appbar::AppbarPlacement) {
    if let Some(state) = window_state_mut(window) {
        state.appbar = Some(placement);
    }
}

/// Claim (`on`) or give back the auto-hide slot of `edge` on `monitor`.
pub(super) fn set_auto_hide(window: HWND, edge: DockEdge, monitor: ScreenRectangle, on: bool) -> bool {
    let mut data = slot_data(window, edge, monitor);
    data.lParam = LPARAM(isize::from(on));
    // SAFETY: a correctly sized APPBARDATA naming this window and a monitor.
    unsafe { SHAppBarMessage(ABM_SETAUTOHIDEBAREX, &mut data) != 0 }
}

/// Whether another live window holds the auto-hide slot of `edge` on
/// `monitor`. A holder that is gone frees the slot.
fn slot_taken(window: HWND, edge: DockEdge, monitor: ScreenRectangle) -> bool {
    let mut data = slot_data(window, edge, monitor);
    // SAFETY: a correctly sized APPBARDATA; the answer is a window handle.
    let holder = HWND(unsafe { SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut data) } as _);
    // SAFETY: `IsWindow` only checks the handle.
    !holder.0.is_null() && holder != window && unsafe { IsWindow(Some(holder)) }.as_bool()
}

fn slot_data(window: HWND, edge: DockEdge, monitor: ScreenRectangle) -> APPBARDATA {
    APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: window,
        uEdge: match edge {
            DockEdge::Left => ABE_LEFT,
            DockEdge::Top => ABE_TOP,
            DockEdge::Right => ABE_RIGHT,
            DockEdge::Bottom => ABE_BOTTOM,
        },
        rc: RECT {
            left: monitor.left,
            top: monitor.top,
            right: monitor.right,
            bottom: monitor.bottom,
        },
        ..Default::default()
    }
}
