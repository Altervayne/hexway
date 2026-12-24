//! A bar that pops out stays an appbar but reserves nothing: it releases its
//! band and registers as its edge's auto-hide bar, so the shell knows the
//! edge is taken and keeps its own auto-hide off it, and well-behaved apps
//! keep a maximized window's last row clear for it. The window keeps its
//! place over the band and never resizes. An edge the Windows taskbar holds,
//! shown or auto-hidden, is refused, and so is a slot another live window
//! holds; a slot left by a Hexway that ended without releasing it names a
//! dead window and counts as free. The Windows taskbar Hexway hides keeps
//! its edge's slot, so that edge stays refused while it is hidden. Each slot
//! a bar holds is also kept here for the tray thread, which answers apps'
//! auto-hide queries from Hexway's bars alone while it holds the role.

// -- Std Imports --
use std::sync::{Mutex, PoisonError};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETAUTOHIDEBAREX, ABM_SETAUTOHIDEBAREX,
    APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IsWindow, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
};

// -- Crate Imports --
use super::appbar::AppbarReservation;
use super::appbar_direct::appbar_message;
use super::appbar_negotiation::{
    RepositionMode, register_appbar, reposition_appbar, unregister_appbar,
};
use super::foreign::traced_window;
use super::monitor::{ScreenRectangle, enumerate_monitors};
use super::taskbar::windows_taskbar_edges;
use super::window_state::window_state_mut;
use crate::config::DockEdge;
use crate::tray::AutoHideSlot;

/// The auto-hide slots Hexway's bars hold, as the shell granted them.
static HELD_SLOTS: Mutex<Vec<AutoHideSlot>> = Mutex::new(Vec::new());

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
    /// placed over the band `placement` and `overhang` pixels past it, and return
    /// where the window now stands. A bar already hiding there only moves; one
    /// hiding on another edge or screen gives that slot back first.
    pub fn pop_out(
        &self,
        edge: DockEdge,
        placement: ScreenRectangle,
        overhang: i32,
        monitor: ScreenRectangle,
    ) -> Result<ScreenRectangle, PopOutRefusal> {
        let window = self.window;
        let stored = window_state_mut(window).and_then(|state| state.appbar);
        let Some(mut stored) = stored else {
            return Err(PopOutRefusal::Refused);
        };
        stored.overhang = overhang;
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
        let wanted = stored.window_of(placement);
        // SAFETY: a valid window owned by this thread; it moves over its band.
        unsafe {
            let _ = SetWindowPos(
                window,
                None,
                wanted.left,
                wanted.top,
                wanted.width(),
                wanted.height(),
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        Ok(wanted)
    }

    /// Stop hiding and reserve the band on `edge` again at `placement`,
    /// returning where the window now stands, as `reassert` does.
    pub fn stay_out(&self, edge: DockEdge, placement: ScreenRectangle, overhang: i32) -> ScreenRectangle {
        if let Some(mut stored) = window_state_mut(self.window).and_then(|state| state.appbar) {
            if let Some(monitor) = stored.auto_hide.take() {
                set_auto_hide(self.window, stored.edge, monitor, false);
            }
            store(self.window, stored);
        }
        self.reassert(edge, placement, overhang)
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
    let granted = appbar_message(ABM_SETAUTOHIDEBAREX, &mut data) != 0;
    note_slot(window, edge, monitor, on && granted);
    granted
}

/// Keep the slot of `edge` on `monitor` as held by `window`, or forget it.
fn note_slot(window: HWND, edge: DockEdge, monitor: ScreenRectangle, held: bool) {
    let ScreenRectangle { left, top, right, bottom } = monitor;
    let slot = AutoHideSlot { window: window.0 as isize, edge: edge_code(edge), screen: (left, top, right, bottom) };
    let mut slots = HELD_SLOTS.lock().unwrap_or_else(PoisonError::into_inner);
    slots.retain(|kept| (kept.edge, kept.screen) != (slot.edge, slot.screen) && kept.window != slot.window);
    if held {
        slots.push(slot);
    }
}

/// The auto-hide slots Hexway's bars hold now.
pub(in crate::platform) fn held_auto_hide_slots() -> Vec<AutoHideSlot> {
    HELD_SLOTS.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Whether another live window holds the auto-hide slot of `edge` on
/// `monitor`. A holder that is gone frees the slot.
fn slot_taken(window: HWND, edge: DockEdge, monitor: ScreenRectangle) -> bool {
    slot_holder(window, edge, monitor).is_some_and(|holder| holder != window)
}

/// The live window that holds the auto-hide slot of `edge` on `monitor`, as
/// the shell answers `window`.
fn slot_holder(window: HWND, edge: DockEdge, monitor: ScreenRectangle) -> Option<HWND> {
    let mut data = slot_data(window, edge, monitor);
    let holder = HWND(appbar_message(ABM_GETAUTOHIDEBAREX, &mut data) as _);
    // SAFETY: `IsWindow` only checks the handle.
    (!holder.0.is_null() && unsafe { IsWindow(Some(holder)) }.as_bool()).then_some(holder)
}

/// Say which window holds the auto-hide slot of each edge of each screen
/// that has a holder. Apps commonly keep a maximized window's last row or
/// column clear on such an edge.
pub fn say_auto_hide_holders() {
    let Ok(monitors) = enumerate_monitors() else {
        return;
    };
    for monitor in monitors {
        for (edge, named) in auto_hide_holders(monitor.bounds) {
            eprintln!("{}", holder_line(&named, edge, monitor.bounds));
        }
    }
}

/// Each edge of the screen `monitor` whose auto-hide slot a live window
/// holds, with that window named by class and program file.
pub fn auto_hide_holders(monitor: ScreenRectangle) -> Vec<(DockEdge, String)> {
    [DockEdge::Top, DockEdge::Bottom, DockEdge::Left, DockEdge::Right]
        .into_iter()
        .filter_map(|edge| slot_holder(HWND::default(), edge, monitor).map(|holder| (edge, traced_window(holder))))
        .collect()
}

/// The line naming the window `named` that holds the slot of `edge` on the
/// screen at `screen`.
fn holder_line(named: &str, edge: DockEdge, screen: ScreenRectangle) -> String {
    let edge = match edge {
        DockEdge::Top => "top",
        DockEdge::Bottom => "bottom",
        DockEdge::Left => "left",
        DockEdge::Right => "right",
    };
    let ScreenRectangle { left, top, right, bottom } = screen;
    format!("hexway: {named} holds the auto-hide slot on the {edge} edge of the screen at ({left}, {top}, {right}, {bottom})")
}

fn slot_data(window: HWND, edge: DockEdge, monitor: ScreenRectangle) -> APPBARDATA {
    APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: window,
        uEdge: edge_code(edge),
        rc: RECT {
            left: monitor.left,
            top: monitor.top,
            right: monitor.right,
            bottom: monitor.bottom,
        },
        ..Default::default()
    }
}

/// The shell's number for `edge`.
fn edge_code(edge: DockEdge) -> u32 {
    match edge {
        DockEdge::Left => ABE_LEFT,
        DockEdge::Top => ABE_TOP,
        DockEdge::Right => ABE_RIGHT,
        DockEdge::Bottom => ABE_BOTTOM,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::holder_line;
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;

    #[test]
    fn a_slot_holder_is_named_with_its_edge_and_screen() {
        let main = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };
        let side = ScreenRectangle { left: -2560, top: 0, right: 0, bottom: 1440 };
        assert_eq!(
            holder_line("Shell_TrayWnd/explorer.exe", DockEdge::Bottom, main),
            "hexway: Shell_TrayWnd/explorer.exe holds the auto-hide slot on the bottom edge of the screen at \
             (0, 0, 1920, 1080)"
        );
        assert!(holder_line("A/b.exe", DockEdge::Left, side).ends_with("on the left edge of the screen at (-2560, 0, 0, 1440)"));
        assert_ne!(holder_line("A/b.exe", DockEdge::Bottom, main), holder_line("A/b.exe", DockEdge::Bottom, side));
    }
}
