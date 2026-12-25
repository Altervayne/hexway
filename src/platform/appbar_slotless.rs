//! A dock that hides stays an appbar, reserves nothing and claims no auto-hide
//! slot. The bottom edge's slot belongs to the Windows taskbar, held by Hexway
//! or shown, and a claim would only be refused; without one, Hexway's dock
//! listens on the last rows of its own window instead. The cost is that an
//! app never learns the edge is taken, so a maximized window does not keep its
//! last row clear. The registration stays, for the shell's word of layout
//! changes and fullscreen windows. A dock stands on what the Windows taskbar
//! leaves it: on the screen's edge, or on the taskbar while that one shows and
//! stays; a taskbar that hides itself at the bottom owns that edge. One Hexway
//! holds never does, though Explorer shows it for a moment on every layout pass:
//! a dock that gave way to that moment would reserve its band, which is a layout
//! pass, and take it back at the next, without end.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};

// -- Crate Imports --
use super::appbar::{AppbarPlacement, AppbarReservation};
use super::appbar_autohide::release_auto_hide;
use super::appbar_negotiation::{register_appbar, unregister_appbar};
use super::monitor::ScreenRectangle;
use super::taskbar::{hexway_hides_taskbars, windows_taskbar_depths};
use super::window::WindowHandle;
use super::window_state::window_state_mut;
use crate::config::DockEdge;

/// How far a taskbar's window and the work area beside it may disagree, in
/// pixels.
const TASKBAR_SLACK: i32 = 2;
/// The most a taskbar that hid itself still reaches into the screen, in pixels.
const SLIVER: i32 = 8;

impl AppbarPlacement {
    /// Whether the bar holds a band, and so negotiates for it.
    pub(super) fn reserves(&self) -> bool {
        self.auto_hide.is_none() && !self.slotless
    }
}

impl AppbarReservation {
    /// Reserve nothing on `edge` and claim no slot, the window placed over the
    /// band `placement` and `overhang` pixels past it. Returns where the window
    /// now stands. A band or a slot the bar held is given back first; a bar
    /// already hiding this way only moves.
    pub fn hide_slotless(&self, edge: DockEdge, placement: ScreenRectangle, overhang: i32) -> ScreenRectangle {
        let window = self.window;
        let stored = window_state_mut(window).and_then(|state| state.appbar);
        if stored.is_none_or(|stored| !stored.slotless) {
            release_auto_hide(window);
            // A removal and a new registration give the band back.
            unregister_appbar(window);
            register_appbar(window);
        }
        let hidden = AppbarPlacement { edge, desired: placement, granted: None, auto_hide: None, slotless: true, overhang };
        if let Some(state) = window_state_mut(window) {
            state.appbar = Some(hidden);
        }
        place(window, hidden.window_of(placement))
    }
}

/// Put `window` at `wanted`, unless it stands there.
fn place(window: HWND, wanted: ScreenRectangle) -> ScreenRectangle {
    if WindowHandle::from_raw(window).screen_bounds() != wanted {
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
    }
    wanted
}

/// The row a hiding dock's band ends on, at the bottom of the screen `monitor`;
/// `None` where a Windows taskbar that hides itself, and that Hexway does not
/// hold, keeps that edge. `free` is the last row left to windows by all but the
/// dock: its band's own foot while it holds one, and the work area's otherwise.
pub fn dock_ground(monitor: ScreenRectangle, free: Option<i32>) -> Option<i32> {
    // Asked first: whether a held taskbar's window shows right now says nothing.
    if hexway_hides_taskbars() {
        return Some(monitor.bottom);
    }
    let taskbar = windows_taskbar_depths(monitor).into_iter().find(|(edge, _)| *edge == DockEdge::Bottom);
    ground_over(monitor.bottom, free, taskbar.map(|(_, depth)| depth))
}

/// The same, for a taskbar reaching `depth` pixels in at the bottom. One that
/// shows for good keeps windows off itself; one that hides itself does not,
/// even while it is out, and leaves a sliver while it is away.
fn ground_over(bottom: i32, free: Option<i32>, depth: Option<i32>) -> Option<i32> {
    match depth {
        None | Some(0) => Some(bottom),
        Some(depth) if depth <= SLIVER => None,
        Some(depth) => free.is_none_or(|free| free <= bottom - depth + TASKBAR_SLACK).then_some(bottom - depth),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::ground_over;

    #[test]
    fn a_dock_stands_on_the_screen_s_edge_or_on_a_taskbar_that_stays() {
        assert_eq!(ground_over(1080, Some(1080), None), Some(1080), "no taskbar at the bottom, or one Hexway hides");
        assert_eq!(ground_over(1080, Some(1032), Some(48)), Some(1032), "on the taskbar");
        assert_eq!(ground_over(1080, Some(992), Some(48)), Some(1032), "another app's band above it");
        assert_eq!(ground_over(1035, Some(987), Some(48)), Some(987), "a screen placed higher");
        assert_eq!(ground_over(1080, None, Some(48)), Some(1032));
    }

    #[test]
    fn a_taskbar_that_hides_itself_keeps_the_edge_while_it_is_away_and_while_it_is_out() {
        assert_eq!(ground_over(1080, Some(1080), Some(2)), None, "a sliver");
        assert_eq!(ground_over(1080, Some(992), Some(2)), None, "a sliver under another app's band");
        assert_eq!(ground_over(1080, Some(1080), Some(48)), None, "out for a moment");
    }

    #[test]
    fn a_held_taskbar_explorer_shows_on_each_layout_pass_never_moves_the_dock() {
        // Explorer answers each band given or taken with a layout pass, its
        // held taskbar out for that moment.
        let passes = |ground: fn(bool) -> Option<i32>| {
            let (mut hides, mut out, mut changes) = (false, true, 0);
            for _ in 0..50 {
                let wants = ground(out).is_some();
                out = wants != hides;
                changes += u32::from(out);
                hides = wants;
            }
            (hides, changes)
        };
        let read_from_its_window = |out: bool| ground_over(1080, Some(1080), out.then_some(48));
        assert!(passes(read_from_its_window).1 > 20, "the loop this is about");
        assert_eq!(passes(|_| Some(1080)), (true, 1), "a held taskbar's window is not asked");

        let own = include_str!("appbar_slotless.rs").split("#[cfg(test)]").next().expect("the code above the tests");
        let ground = &own[own.find("pub fn dock_ground(").expect("the ground")..];
        let (held, read) = (ground.find("if hexway_hides_taskbars() {"), ground.find("windows_taskbar_depths(monitor)"));
        assert!(held.is_some() && held < read, "the hold is asked before the window is read");
    }
}
