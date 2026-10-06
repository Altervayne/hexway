//! Appbar registration via `SHAppBarMessage`: register the window, reserve
//! screen space on a docking edge, and release it on `Drop`. The appbar's side
//! of the shell contract lives here too, driven by the message loop: a layout
//! change notification becomes one posted re-assert that renegotiates only when
//! the result would differ from what was last granted, a fullscreen window makes
//! the bar step aside, and every move of the window is reported back.

// -- Std Imports --
use std::cell::Cell;
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS,
    ABM_WINDOWPOSCHANGED, ABN_FULLSCREENAPP, ABN_POSCHANGED, APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, HWND_BOTTOM, HWND_TOPMOST, MSGFLT_ALLOW, PostMessageW,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
};

// -- Crate Imports --
use crate::config::DockEdge;
use super::Error;
use super::message_loop::{APPBAR_CALLBACK_MESSAGE, APPBAR_REASSERT_MESSAGE};
use super::monitor::ScreenRectangle;
use super::window::{Window, WindowHandle, window_state_mut};

// ####################
// # Stored placement #
// ####################

/// The docking edge, the desired rectangle, and the rectangle the shell last
/// granted for a window's appbar, kept in the per-window state so the position
/// can be re-asserted on `ABN_POSCHANGED`.
#[derive(Clone, Copy)]
pub(super) struct AppbarPlacement {
    pub(super) edge: DockEdge,
    pub(super) desired: ScreenRectangle,
    /// What the last `ABM_SETPOS` returned. A re-assert compares against this,
    /// never `desired`: a bar stacked beside another appbar never gets `desired`
    /// back, so comparing with it would renegotiate on every notification.
    pub(super) granted: Option<ScreenRectangle>,
}

/// Whether a reposition always commits, or stops when nothing would change.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RepositionMode {
    /// Registration, a new desired rectangle, or a renewal: always `ABM_SETPOS`.
    Forced,
    /// A re-assert after another appbar moved: skips `ABM_SETPOS` and the move
    /// when the shell would grant the same rectangle the window already has.
    IfChanged,
}

// ######################
// # Reservation (RAII) #
// ######################

/// A live appbar registration. Releases the reserved screen space (`ABM_REMOVE`)
/// on `Drop`, so drop it before the window it belongs to.
pub struct AppbarReservation {
    window: HWND,
}

impl Drop for AppbarReservation {
    fn drop(&mut self) {
        // Forget the placement first, so a re-assert still queued for this window
        // and the window's last moves no longer speak for a removed appbar.
        if let Some(state) = window_state_mut(self.window) {
            state.appbar = None;
        }
        unregister_appbar(self.window);
    }
}

impl AppbarReservation {
    /// Re-assert the reserved space with a new rectangle, for example after a
    /// per-monitor DPI change rescales the bar's thickness. Updates the stored
    /// placement and re-runs the query/set/move negotiation, returning the final
    /// reserved rectangle the system granted.
    pub fn reassert(&self, edge: DockEdge, placement: ScreenRectangle) -> ScreenRectangle {
        let stored = AppbarPlacement {
            edge,
            desired: placement,
            granted: None,
        };
        if let Some(state) = window_state_mut(self.window) {
            state.appbar = Some(stored);
        }
        reposition_appbar(self.window, stored, RepositionMode::Forced)
    }

    /// Register the window again after the shell restarted and re-assert the
    /// stored placement, returning the reserved rectangle. `TaskbarCreated` also
    /// arrives without a restart, while this window is still registered, and
    /// `ABM_NEW` then refuses; removing the registration and asking again covers
    /// both cases, so only a second refusal is an error.
    pub fn renew(&self) -> Result<ScreenRectangle, Error> {
        if !register_appbar(self.window) {
            unregister_appbar(self.window);
            if !register_appbar(self.window) {
                return Err(Error::AppbarRegistrationFailed);
            }
        }
        let placement = window_state_mut(self.window).and_then(|state| state.appbar);
        let Some(placement) = placement else {
            return Err(Error::AppbarRegistrationFailed);
        };
        Ok(reposition_appbar(
            self.window,
            placement,
            RepositionMode::Forced,
        ))
    }
}

/// Register `window` as an appbar and reserve screen space on `edge`, sized to
/// `placement`. The desired rectangle is negotiated against existing appbars.
pub fn reserve_appbar_space(
    window: &Window,
    edge: DockEdge,
    placement: ScreenRectangle,
) -> Result<AppbarReservation, Error> {
    let raw = window.handle().hwnd();

    // Explorer runs unelevated; an elevated Hexway only hears its callbacks once
    // the message is allowed through. The result is ignored on purpose: the call
    // changes nothing for an unelevated process.
    // SAFETY: a valid window owned by this thread; no change-filter struct.
    unsafe {
        let _ = ChangeWindowMessageFilterEx(raw, APPBAR_CALLBACK_MESSAGE, MSGFLT_ALLOW, None);
    }

    if !register_appbar(raw) {
        return Err(Error::AppbarRegistrationFailed);
    }

    let stored = AppbarPlacement {
        edge,
        desired: placement,
        granted: None,
    };
    if let Some(state) = window_state_mut(raw) {
        state.appbar = Some(stored);
    }
    reposition_appbar(raw, stored, RepositionMode::Forced);
    // A bar built while a fullscreen window is open joins the others below it.
    if FULLSCREEN_OPEN.with(Cell::get) {
        step_aside_for_fullscreen(raw, true);
    }

    Ok(AppbarReservation { window: raw })
}

// ###################
// # Shell callbacks #
// ###################

thread_local! {
    /// Set while the caller holds the posted re-asserts back.
    static REASSERTS_HELD: Cell<bool> = const { Cell::new(false) };
    /// Set from the shell's report that a fullscreen window opened until it
    /// reports that the window closed.
    static FULLSCREEN_OPEN: Cell<bool> = const { Cell::new(false) };
}

/// Hold back, or release, the re-asserts that layout notifications post. While
/// the display topology settles, every stored placement may name a monitor that
/// is gone, so a held re-assert is dropped; the caller re-asserts every bar from
/// fresh bounds once it releases them. UI thread only.
pub fn hold_appbar_reasserts(held: bool) {
    REASSERTS_HELD.with(|reasserts_held| reasserts_held.set(held));
}

/// Answer a notification on the appbar callback message. A layout change is
/// coalesced into one posted re-assert: the notification can arrive nested
/// inside another appbar's `SHAppBarMessage`, and renegotiating there would run
/// a second negotiation inside the first. The re-asserts are also capped per
/// bar, so two appbars that disagree cannot answer each other forever. A
/// fullscreen window opening or closing moves the bar out of the topmost band
/// and back.
pub(super) fn handle_appbar_callback(window: HWND, wparam: WPARAM, lparam: LPARAM) {
    let Some(state) = window_state_mut(window) else {
        return;
    };
    if state.appbar.is_none() {
        return;
    }
    match wparam.0 as u32 {
        ABN_POSCHANGED => {
            if state.appbar_reassert_pending
                || !state.appbar_reassert_budget.try_spend(Instant::now())
            {
                return;
            }
            state.appbar_reassert_pending = true;
            // SAFETY: only enqueues a message for this thread's own window.
            let posted = unsafe {
                PostMessageW(Some(window), APPBAR_REASSERT_MESSAGE, WPARAM(0), LPARAM(0))
            };
            // A failed post must not leave the flag set, or no later
            // notification would ever post again.
            if posted.is_err() {
                if let Some(state) = window_state_mut(window) {
                    state.appbar_reassert_pending = false;
                }
            }
        }
        ABN_FULLSCREENAPP => {
            let fullscreen_opened = lparam.0 != 0;
            FULLSCREEN_OPEN.with(|fullscreen_open| fullscreen_open.set(fullscreen_opened));
            step_aside_for_fullscreen(window, fullscreen_opened);
        }
        _ => {}
    }
}

/// Run the re-assert a layout change posted: renegotiate only if the shell would
/// now grant a different rectangle, or the window has left the one it holds.
pub(super) fn handle_appbar_reassert(window: HWND) {
    let placement = window_state_mut(window).and_then(|state| {
        state.appbar_reassert_pending = false;
        state.appbar
    });
    if REASSERTS_HELD.with(Cell::get) {
        return;
    }
    if let Some(placement) = placement {
        reposition_appbar(window, placement, RepositionMode::IfChanged);
    }
}

/// Tell the shell a registered appbar's window moved or changed z-order, as the
/// appbar contract asks on every `WM_WINDOWPOSCHANGED`.
pub(super) fn report_appbar_moved(window: HWND) {
    let registered = window_state_mut(window).is_some_and(|state| state.appbar.is_some());
    if !registered {
        return;
    }
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: window,
        ..Default::default()
    };
    // SAFETY: `data` is a correctly sized APPBARDATA naming this window.
    unsafe {
        SHAppBarMessage(ABM_WINDOWPOSCHANGED, &mut data);
    }
}

/// Leave the topmost band while a fullscreen window is open, and rejoin it when
/// the window closes. `HWND_BOTTOM` is deliberate: `HWND_NOTOPMOST` would put
/// the bar at the top of the normal band, still above a borderless fullscreen
/// window. The notification does not say which monitor went fullscreen, so
/// every bar steps aside.
fn step_aside_for_fullscreen(window: HWND, fullscreen_opened: bool) {
    let insert_after = if fullscreen_opened {
        HWND_BOTTOM
    } else {
        HWND_TOPMOST
    };
    // SAFETY: a valid window owned by this thread; only the z-order changes, so
    // the position and size passed are ignored under SWP_NOMOVE | SWP_NOSIZE.
    unsafe {
        let _ = SetWindowPos(
            window,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

// ###############
// # Negotiation #
// ###############

/// Run the query/set/move negotiation that reserves space and positions the
/// window, returning the reserved rectangle. `placement` is a copy: no borrow of
/// the window state is held across `SHAppBarMessage` or `SetWindowPos`, since
/// both can dispatch nested messages that borrow the same state.
fn reposition_appbar(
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

    // SAFETY: a valid APPBARDATA. ABM_QUERYPOS adjusts `rc` to avoid other
    // appbars.
    unsafe {
        SHAppBarMessage(ABM_QUERYPOS, &mut data);
    }
    let candidate = granted_candidate(screen_rectangle_from(data.rc), placement.edge, thickness);
    let window_rectangle = WindowHandle::from_raw(window).screen_bounds();
    if mode == RepositionMode::IfChanged
        && reservation_unchanged(candidate, placement.granted, window_rectangle)
    {
        return candidate;
    }

    data.rc = rect_from(candidate);
    // SAFETY: a valid APPBARDATA; ABM_SETPOS commits the space.
    unsafe {
        SHAppBarMessage(ABM_SETPOS, &mut data);
    }
    let reserved = screen_rectangle_from(data.rc);
    if let Some(stored) = window_state_mut(window).and_then(|state| state.appbar.as_mut()) {
        stored.granted = Some(reserved);
    }

    if window_rectangle != reserved {
        // SAFETY: a valid window; move it to the reserved rectangle.
        unsafe {
            let _ = SetWindowPos(
                window,
                None,
                reserved.left,
                reserved.top,
                reserved.width(),
                reserved.height(),
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }
    reserved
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
/// last time, and the window still sits there.
fn reservation_unchanged(
    candidate: ScreenRectangle,
    granted: Option<ScreenRectangle>,
    window_rectangle: ScreenRectangle,
) -> bool {
    granted == Some(candidate) && window_rectangle == candidate
}

// ###########
// # Helpers #
// ###########

/// Register `window` as an appbar with its callback message (`ABM_NEW`). False
/// when the shell refuses: it is not ready, or the window is already registered.
fn register_appbar(window: HWND) -> bool {
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: window,
        uCallbackMessage: APPBAR_CALLBACK_MESSAGE,
        ..Default::default()
    };
    // SAFETY: `data` names this window and the callback message.
    unsafe { SHAppBarMessage(ABM_NEW, &mut data) != 0 }
}

/// Remove `window`'s appbar registration, releasing its space (`ABM_REMOVE`).
fn unregister_appbar(window: HWND) {
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: window,
        ..Default::default()
    };
    // SAFETY: `data` is a correctly sized APPBARDATA naming this window.
    unsafe {
        SHAppBarMessage(ABM_REMOVE, &mut data);
    }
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
        assert!(reservation_unchanged(candidate, Some(candidate), candidate));
    }

    #[test]
    fn a_changed_candidate_renegotiates() {
        let granted = rectangle(0, 1040, 1920, 1080);
        let candidate = granted_candidate(QUERIED, DockEdge::Bottom, 40);
        assert!(!reservation_unchanged(candidate, Some(granted), granted));
    }

    #[test]
    fn a_window_off_its_reservation_renegotiates() {
        let candidate = granted_candidate(QUERIED, DockEdge::Bottom, 40);
        let moved = rectangle(0, 0, 1920, 40);
        assert!(!reservation_unchanged(candidate, Some(candidate), moved));
    }

    #[test]
    fn a_reservation_never_granted_renegotiates() {
        let candidate = granted_candidate(QUERIED, DockEdge::Bottom, 40);
        assert!(!reservation_unchanged(candidate, None, candidate));
    }
}
