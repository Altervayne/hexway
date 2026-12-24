//! The appbar negotiation: register and remove a window as an appbar, and the
//! query, set and move sequence that reserves its band, skipped when a re-assert
//! would change nothing; a read of a band that only queries; and the same
//! queries asked both through the shell and as Hexway's own copy.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETTASKBARPOS, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS,
    APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};

// -- Crate Imports --
use super::appbar::{AppbarPlacement, AppbarReservation};
use super::appbar_direct::{appbar_message, query_both_ways};
use super::monitor::ScreenRectangle;
use super::reserved_messages::APPBAR_CALLBACK_MESSAGE;
use super::window::WindowHandle;
use super::window_state::window_state_mut;
use crate::config::DockEdge;

// ###################
// # Reposition mode #
// ###################

/// Whether a reposition always commits, or stops when nothing would change.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RepositionMode {
    /// Registration, a new desired rectangle, or a renewal: always `ABM_SETPOS`.
    Forced,
    /// A re-assert after another appbar moved: skips `ABM_SETPOS` and the move
    /// when the shell would grant the same rectangle the window already has.
    IfChanged,
}

// ###############
// # Negotiation #
// ###############

/// Run the query/set/move negotiation that reserves space and positions the
/// window, returning where it stands: the reserved band and the placement's
/// overhang past it. `placement` is a copy: no borrow of the window state is
/// held across an appbar message or `SetWindowPos`, since both can dispatch
/// nested messages that borrow the same state.
pub(super) fn reposition_appbar(
    window: HWND,
    placement: AppbarPlacement,
    mode: RepositionMode,
) -> ScreenRectangle {
    let thickness = edge_thickness(placement.edge, placement.desired);

    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: window,
        uEdge: edge_to_appbar_edge(placement.edge),
        rc: rect_from(placement.desired),
        ..Default::default()
    };

    // ABM_QUERYPOS adjusts `rc` to avoid other appbars.
    appbar_message(ABM_QUERYPOS, &mut data);
    let candidate = granted_candidate(screen_rectangle_from(data.rc), placement.edge, thickness);
    let window_rectangle = WindowHandle::from_raw(window).screen_bounds();
    if mode == RepositionMode::IfChanged
        && reservation_unchanged(candidate, placement.granted, (placement.window_of(candidate), window_rectangle))
    {
        return window_rectangle;
    }

    data.rc = rect_from(candidate);
    appbar_message(ABM_SETPOS, &mut data);
    let reserved = screen_rectangle_from(data.rc);
    if let Some(stored) = window_state_mut(window).and_then(|state| state.appbar.as_mut()) {
        stored.granted = Some(reserved);
    }

    let wanted = placement.window_of(reserved);
    if window_rectangle != wanted {
        // SAFETY: a valid window; move it over the reserved band.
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

/// The rectangle to ask the shell for: the queried rectangle, cut back to the
/// bar's thickness from the docked edge. `ABM_QUERYPOS` only moves the edges
/// that collide with other appbars, so the thickness is re-applied after it.
fn granted_candidate(queried: ScreenRectangle, edge: DockEdge, thickness: i32) -> ScreenRectangle {
    let mut candidate = queried;
    match edge {
        DockEdge::Top => candidate.bottom = candidate.top + thickness,
        DockEdge::Bottom => candidate.top = candidate.bottom - thickness,
        DockEdge::Left => candidate.right = candidate.left + thickness,
        DockEdge::Right => candidate.left = candidate.right - thickness,
    }
    candidate
}

/// Whether a re-assert can stop: the shell would grant exactly what it granted
/// last time, and the window still stands at `wanted`, its place over that band.
fn reservation_unchanged(
    candidate: ScreenRectangle,
    granted: Option<ScreenRectangle>,
    (wanted, window_rectangle): (ScreenRectangle, ScreenRectangle),
) -> bool {
    granted == Some(candidate) && window_rectangle == wanted
}

// ###########
// # Reading #
// ###########

/// A bar's band as the shell sees it now, read without changing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BandReading {
    pub edge: DockEdge,
    /// The rectangle the bar asks for: its band flush with the edge.
    pub desired: ScreenRectangle,
    /// What `ABM_QUERYPOS` answers for `desired` now; a query reserves
    /// nothing.
    pub queried: ScreenRectangle,
    /// What the last `ABM_SETPOS` granted.
    pub granted: Option<ScreenRectangle>,
}

impl AppbarReservation {
    /// The bar's band as the shell sees it now; `None` once it is no longer
    /// an appbar.
    pub fn band_reading(&self) -> Option<BandReading> {
        let placement = window_state_mut(self.window).and_then(|state| state.appbar)?;
        let mut data = query_of(self.window, placement);
        appbar_message(ABM_QUERYPOS, &mut data);
        Some(BandReading {
            edge: placement.edge,
            desired: placement.desired,
            queried: screen_rectangle_from(data.rc),
            granted: placement.granted,
        })
    }

    /// The bar's `ABM_QUERYPOS`, when it reserves a band, and the taskbar's
    /// `ABM_GETTASKBARPOS`, each asked through the shell and as the copy sent
    /// straight to Explorer's tray, before Hexway's tray is first. A query
    /// Explorer has nothing to adjust in comes back unchanged even from a
    /// copy it could not read, so the taskbar's position, which starts out
    /// empty, is asked too.
    pub fn copy_readings(&self) -> Vec<CopyReading> {
        let placement = window_state_mut(self.window).and_then(|state| state.appbar);
        let taskbar = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.window, ..Default::default() };
        let mut asked = vec![(ABM_GETTASKBARPOS, taskbar)];
        let band = placement.filter(|placement| placement.auto_hide.is_none());
        asked.extend(band.map(|placement| (ABM_QUERYPOS, query_of(self.window, placement))));
        asked
            .into_iter()
            .map(|(message, data)| {
                let (shell, copy) = query_both_ways(message, &data);
                CopyReading { through_shell: screen_rectangle_from(shell), through_copy: copy.map(screen_rectangle_from) }
            })
            .collect()
    }
}

/// One appbar message asked through the shell and as Hexway's own copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopyReading {
    pub through_shell: ScreenRectangle,
    /// `None` when the copy did not land or its rectangle did not read back.
    pub through_copy: Option<ScreenRectangle>,
}

/// The query of `window`'s band as `placement` wants it.
fn query_of(window: HWND, placement: AppbarPlacement) -> APPBARDATA {
    APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: window,
        uEdge: edge_to_appbar_edge(placement.edge),
        rc: rect_from(placement.desired),
        ..Default::default()
    }
}

// ###########
// # Helpers #
// ###########

/// Register `window` as an appbar with its callback message (`ABM_NEW`). False
/// when the shell refuses: it is not ready, or the window is already registered.
pub(super) fn register_appbar(window: HWND) -> bool {
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: window,
        uCallbackMessage: APPBAR_CALLBACK_MESSAGE,
        ..Default::default()
    };
    appbar_message(ABM_NEW, &mut data) != 0
}

/// Remove `window`'s appbar registration, releasing its space (`ABM_REMOVE`).
pub(super) fn unregister_appbar(window: HWND) {
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: window,
        ..Default::default()
    };
    appbar_message(ABM_REMOVE, &mut data);
}

fn edge_to_appbar_edge(edge: DockEdge) -> u32 {
    match edge {
        DockEdge::Left => ABE_LEFT,
        DockEdge::Top => ABE_TOP,
        DockEdge::Right => ABE_RIGHT,
        DockEdge::Bottom => ABE_BOTTOM,
    }
}

fn edge_thickness(edge: DockEdge, rectangle: ScreenRectangle) -> i32 {
    match edge {
        DockEdge::Top | DockEdge::Bottom => rectangle.bottom - rectangle.top,
        DockEdge::Left | DockEdge::Right => rectangle.right - rectangle.left,
    }
}

fn rect_from(rectangle: ScreenRectangle) -> RECT {
    RECT {
        left: rectangle.left,
        top: rectangle.top,
        right: rectangle.right,
        bottom: rectangle.bottom,
    }
}

fn screen_rectangle_from(rectangle: RECT) -> ScreenRectangle {
    ScreenRectangle {
        left: rectangle.left,
        top: rectangle.top,
        right: rectangle.right,
        bottom: rectangle.bottom,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{granted_candidate, reservation_unchanged};
    use crate::config::DockEdge;
    use crate::platform::appbar_overhang::window_over;
    use crate::platform::ScreenRectangle;

    fn rectangle(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle {
            left,
            top,
            right,
            bottom,
        }
    }

    /// What `ABM_QUERYPOS` might return on a 1920 x 1080 screen with a 48-pixel
    /// taskbar already on the bottom edge.
    const QUERIED: ScreenRectangle = ScreenRectangle {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1032,
    };

    #[test]
    fn the_thickness_is_cut_from_the_docked_edge() {
        assert_eq!(
            granted_candidate(QUERIED, DockEdge::Top, 40),
            rectangle(0, 0, 1920, 40)
        );
        assert_eq!(
            granted_candidate(QUERIED, DockEdge::Bottom, 40),
            rectangle(0, 992, 1920, 1032)
        );
        assert_eq!(
            granted_candidate(QUERIED, DockEdge::Left, 40),
            rectangle(0, 0, 40, 1032)
        );
        assert_eq!(
            granted_candidate(QUERIED, DockEdge::Right, 40),
            rectangle(1880, 0, 1920, 1032)
        );
    }

    #[test]
    fn an_unchanged_reservation_skips_the_renegotiation() {
        let candidate = granted_candidate(QUERIED, DockEdge::Bottom, 40);
        assert!(reservation_unchanged(candidate, Some(candidate), (candidate, candidate)));
    }

    #[test]
    fn a_changed_candidate_renegotiates() {
        let granted = rectangle(0, 1040, 1920, 1080);
        let candidate = granted_candidate(QUERIED, DockEdge::Bottom, 40);
        assert!(!reservation_unchanged(candidate, Some(granted), (candidate, granted)));
    }

    #[test]
    fn a_window_off_its_reservation_renegotiates() {
        let candidate = granted_candidate(QUERIED, DockEdge::Bottom, 40);
        let moved = rectangle(0, 0, 1920, 40);
        assert!(!reservation_unchanged(candidate, Some(candidate), (candidate, moved)));
    }

    #[test]
    fn a_reservation_never_granted_renegotiates() {
        let candidate = granted_candidate(QUERIED, DockEdge::Bottom, 40);
        assert!(!reservation_unchanged(candidate, None, (candidate, candidate)));
    }

    #[test]
    fn a_window_past_its_band_stands_only_at_its_overhang_on_every_edge() {
        for edge in [DockEdge::Top, DockEdge::Bottom, DockEdge::Left, DockEdge::Right] {
            let band = granted_candidate(QUERIED, edge, 88);
            let wanted = window_over(edge, band, 40);
            assert!(reservation_unchanged(band, Some(band), (wanted, wanted)), "{edge:?}: over its band");
            assert!(!reservation_unchanged(band, Some(band), (wanted, band)), "{edge:?}: a window the size of its band");
            assert!(!reservation_unchanged(band, Some(wanted), (wanted, wanted)), "{edge:?}: the window is no grant");
        }
    }
}
