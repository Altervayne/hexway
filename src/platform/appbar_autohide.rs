//! A bar that pops out stays an appbar but reserves nothing: it releases its
//! band and registers as its edge's auto-hide bar, so the shell knows the
//! edge is taken and keeps its own auto-hide off it, and well-behaved apps
//! keep a maximized window's last row clear for it. The window keeps its
//! place over the band and never resizes. An edge the Windows taskbar holds,
//! shown or auto-hidden, is refused, and so is a slot another live window
//! holds; a slot left by a Hexway that ended without releasing it names a
//! dead window and counts as free.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETAUTOHIDEBAREX, ABM_SETAUTOHIDEBAREX,
    APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowRect, GetWindowThreadProcessId, IsWindow, SWP_NOACTIVATE, SWP_NOZORDER,
    SetWindowPos,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::core::PCWSTR;

// -- Crate Imports --
use super::appbar::AppbarReservation;
use super::appbar_negotiation::{
    RepositionMode, register_appbar, reposition_appbar, unregister_appbar,
};
use super::monitor::ScreenRectangle;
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

/// The window classes of the Windows taskbar on the main screen and on the
/// others.
const TASKBAR_CLASSES: [&str; 2] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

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

// ####################
// # Windows taskbar #
// ####################

/// The edges of the screen `monitor` the Windows taskbar sits on, shown or
/// auto-hidden: read from its windows, never watched.
pub fn windows_taskbar_edges(monitor: ScreenRectangle) -> Vec<DockEdge> {
    windows_taskbar_depths(monitor)
        .into_iter()
        .map(|(edge, _)| edge)
        .collect()
}

/// Whether a taskbar-class window of the process `owner` is the Windows
/// taskbar: one of Hexway's own is not, nor a window no process owns.
fn is_windows_taskbar(owner: u32, own: u32) -> bool {
    owner != 0 && owner != own
}

/// Each edge of the screen `monitor` the Windows taskbar sits on, with how
/// far into the screen it reaches, in pixels: its thickness when shown, a
/// sliver when auto-hidden. A window of the taskbar's class in Hexway's own
/// process is never counted.
pub fn windows_taskbar_depths(monitor: ScreenRectangle) -> Vec<(DockEdge, i32)> {
    // SAFETY: reads this process's id.
    let own = unsafe { GetCurrentProcessId() };
    let mut edges = Vec::new();
    for class in TASKBAR_CLASSES {
        let wide: Vec<u16> = class.encode_utf16().chain(Some(0)).collect();
        let mut after: Option<HWND> = None;
        loop {
            // SAFETY: a NUL-terminated class name; top-level windows only.
            let found =
                unsafe { FindWindowExW(None, after, PCWSTR(wide.as_ptr()), PCWSTR::null()) };
            let Ok(taskbar) = found else {
                break;
            };
            after = Some(taskbar);
            let mut owner = 0;
            // SAFETY: a window the system just named, and an out process id.
            unsafe { GetWindowThreadProcessId(taskbar, Some(&mut owner)) };
            if !is_windows_taskbar(owner, own) {
                continue;
            }
            let mut rect = RECT::default();
            // SAFETY: a window the system just named, and an out rectangle.
            if unsafe { GetWindowRect(taskbar, &mut rect) }.is_ok() {
                let bounds = ScreenRectangle {
                    left: rect.left,
                    top: rect.top,
                    right: rect.right,
                    bottom: rect.bottom,
                };
                if let Some(edge) = taskbar_edge(bounds, monitor) {
                    edges.push((edge, depth_into(bounds, monitor, edge)));
                }
            }
        }
    }
    edges
}

/// How far a taskbar at `taskbar` on `edge` reaches into `monitor`.
pub(super) fn depth_into(taskbar: ScreenRectangle, monitor: ScreenRectangle, edge: DockEdge) -> i32 {
    let depth = match edge {
        DockEdge::Top => taskbar.bottom - monitor.top,
        DockEdge::Bottom => monitor.bottom - taskbar.top,
        DockEdge::Left => taskbar.right - monitor.left,
        DockEdge::Right => monitor.right - taskbar.left,
    };
    depth.clamp(0, monitor.width().min(monitor.height()))
}

/// The rows an auto-hidden taskbar leaves showing on its own screen, at most.
const SLIVER: i32 = 4;

/// The edge of `monitor` a taskbar at `taskbar` sits on, if it sits on that
/// screen: the long side decides whether it runs along the top and bottom or
/// the sides, and its centre which of the two. A taskbar sits on an edge
/// when it lies inside the screen there, or hides past it leaving a sliver;
/// one hidden on a neighbouring screen, crossing onto this one past the
/// shared edge, does not.
pub(super) fn taskbar_edge(taskbar: ScreenRectangle, monitor: ScreenRectangle) -> Option<DockEdge> {
    let overlaps = taskbar.left < monitor.right
        && taskbar.right > monitor.left
        && taskbar.top < monitor.bottom
        && taskbar.bottom > monitor.top;
    if !overlaps {
        return None;
    }
    let center_x = (taskbar.left + taskbar.right) / 2;
    let center_y = (taskbar.top + taskbar.bottom) / 2;
    let edge = if taskbar.width() >= taskbar.height() {
        if center_y < (monitor.top + monitor.bottom) / 2 {
            DockEdge::Top
        } else {
            DockEdge::Bottom
        }
    } else if center_x < (monitor.left + monitor.right) / 2 {
        DockEdge::Left
    } else {
        DockEdge::Right
    };
    let sits = match edge {
        DockEdge::Top => taskbar.top >= monitor.top || taskbar.bottom <= monitor.top + SLIVER,
        DockEdge::Bottom => {
            taskbar.bottom <= monitor.bottom || taskbar.top >= monitor.bottom - SLIVER
        }
        DockEdge::Left => taskbar.left >= monitor.left || taskbar.right <= monitor.left + SLIVER,
        DockEdge::Right => {
            taskbar.right <= monitor.right || taskbar.left >= monitor.right - SLIVER
        }
    };
    sits.then_some(edge)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{is_windows_taskbar, taskbar_edge};
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn a_taskbar_names_the_edge_of_the_screen_it_sits_on_shown_or_hidden() {
        let screen = rect(0, 0, 1920, 1080);
        assert_eq!(taskbar_edge(rect(0, 1032, 1920, 1080), screen), Some(DockEdge::Bottom));
        assert_eq!(
            taskbar_edge(rect(0, 1078, 1920, 1126), screen),
            Some(DockEdge::Bottom),
            "auto-hidden, two pixels showing"
        );
        assert_eq!(taskbar_edge(rect(0, 0, 1920, 48), screen), Some(DockEdge::Top));
        assert_eq!(taskbar_edge(rect(1872, 0, 1920, 1080), screen), Some(DockEdge::Right));
        assert_eq!(taskbar_edge(rect(1920, 1032, 3840, 1080), screen), None, "another screen");
    }

    #[test]
    fn a_hidden_taskbar_crossing_onto_the_screen_below_is_not_that_screens() {
        let upper = rect(0, 0, 1920, 1080);
        let lower = rect(0, 1080, 1920, 2160);
        let hidden = rect(0, 1078, 1920, 1126);
        assert_eq!(taskbar_edge(hidden, upper), Some(DockEdge::Bottom));
        assert_eq!(taskbar_edge(hidden, lower), None);
        let hidden_left = rect(1918, 0, 1966, 1080);
        assert_eq!(taskbar_edge(hidden_left, rect(1920, 0, 3840, 1080)), None);
        assert_eq!(taskbar_edge(hidden_left, upper), Some(DockEdge::Right));
    }

    #[test]
    fn a_taskbar_reaches_its_thickness_into_the_screen_or_a_sliver_when_hidden() {
        let screen = rect(0, 0, 1920, 1080);
        assert_eq!(super::depth_into(rect(0, 1032, 1920, 1080), screen, DockEdge::Bottom), 48);
        assert_eq!(super::depth_into(rect(0, 1078, 1920, 1126), screen, DockEdge::Bottom), 2);
        assert_eq!(super::depth_into(rect(0, 0, 1920, 40), screen, DockEdge::Top), 40);
        assert_eq!(super::depth_into(rect(1860, 0, 1920, 1080), screen, DockEdge::Right), 60);
    }

    #[test]
    fn a_squarish_taskbar_runs_along_its_longer_side() {
        let screen = rect(0, 0, 1920, 1080);
        assert_eq!(taskbar_edge(rect(0, 1000, 100, 1080), screen), Some(DockEdge::Bottom));
        assert_eq!(taskbar_edge(rect(1840, 900, 1920, 1000), screen), Some(DockEdge::Right));
    }

    #[test]
    fn a_taskbar_window_of_hexway_s_own_process_is_never_the_windows_taskbar() {
        assert!(is_windows_taskbar(4120, 9000));
        assert!(!is_windows_taskbar(9000, 9000), "Hexway's own tray window");
        assert!(!is_windows_taskbar(0, 9000), "a window that is gone");
    }
}
