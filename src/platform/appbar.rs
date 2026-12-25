//! Appbar registration through the shell's appbar messages: register the
//! window, reserve screen space on a docking edge, and release it on `Drop`.
//! The appbar's side of the shell contract lives here too, driven by the
//! message loop: a layout change notification becomes one posted re-assert
//! that renegotiates only when the result would differ from what was last
//! granted, a fullscreen window on its screen makes the bar step aside, and
//! every move of the window is reported back.

// -- Std Imports --
use std::cell::Cell;
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Shell::{
    ABM_WINDOWPOSCHANGED, ABN_FULLSCREENAPP, ABN_POSCHANGED, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, MSGFLT_ALLOW, PostMessageW,
};

// -- Crate Imports --
use crate::config::DockEdge;
use super::Error;
use super::appbar_autohide::{release_auto_hide, set_auto_hide};
use super::appbar_direct::appbar_message;
use super::appbar_landing::note_position_changed;
use super::fullscreen::follow_fullscreen;
use super::message_loop::with_current_handler;
use super::system_event::{SystemEvent, note_system_event};
use super::window::WindowHandle;
use super::appbar_negotiation::{
    RepositionMode, register_appbar, reposition_appbar, unregister_appbar,
};
use super::monitor::ScreenRectangle;
use super::reserved_messages::{APPBAR_CALLBACK_MESSAGE, APPBAR_REASSERT_MESSAGE};
use super::window::Window;
use super::window_state::window_state_mut;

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
    /// The screen whose auto-hide slot on `edge` the bar holds while it pops
    /// out, reserving nothing.
    pub(super) auto_hide: Option<ScreenRectangle>,
    /// Whether it hides with no slot at all, reserving nothing.
    pub(super) slotless: bool,
    /// How far the window reaches past its band, in pixels. The rectangles
    /// above are bands, never the window.
    pub(super) overhang: i32,
}

// ######################
// # Reservation (RAII) #
// ######################

/// A live appbar registration. Releases the reserved screen space (`ABM_REMOVE`)
/// on `Drop`, so drop it before the window it belongs to.
pub struct AppbarReservation {
    pub(super) window: HWND,
}

impl Drop for AppbarReservation {
    fn drop(&mut self) {
        // Forget the placement first, so a re-assert still queued for this window
        // and the window's last moves no longer speak for a removed appbar.
        release_auto_hide(self.window);
        if let Some(state) = window_state_mut(self.window) {
            state.appbar = None;
        }
        unregister_appbar(self.window);
    }
}

impl AppbarReservation {
    /// Re-assert the reserved space with a new rectangle, for example after a
    /// per-monitor DPI change rescales the bar's thickness. Updates the stored
    /// placement and re-runs the query/set/move negotiation, returning where the
    /// window now stands: the band the system granted and `overhang` pixels past
    /// it. A bar that hid on an edge gives that edge's slot back first, so a
    /// reserved bar never holds one.
    pub fn reassert(&self, edge: DockEdge, placement: ScreenRectangle, overhang: i32) -> ScreenRectangle {
        release_auto_hide(self.window);
        let stored = AppbarPlacement {
            edge,
            desired: placement,
            granted: None,
            auto_hide: None,
            slotless: false,
            overhang,
        };
        if let Some(state) = window_state_mut(self.window) {
            state.appbar = Some(stored);
        }
        reposition_appbar(self.window, stored, RepositionMode::Forced)
    }

    /// Register the window again after the shell restarted and re-assert the
    /// stored placement, returning where the window now stands. `TaskbarCreated`
    /// also arrives without a restart, while this window is still registered, and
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
        if placement.slotless {
            return Ok(placement.window_of(placement.desired));
        }
        // A bar that hid on its edge claims its slot again, or falls back to
        // its band.
        if let Some(monitor) = placement.auto_hide {
            if set_auto_hide(self.window, placement.edge, monitor, true) {
                return Ok(placement.window_of(placement.desired));
            }
            let reserved = AppbarPlacement {
                auto_hide: None,
                ..placement
            };
            if let Some(state) = window_state_mut(self.window) {
                state.appbar = Some(reserved);
            }
            return Ok(reposition_appbar(self.window, reserved, RepositionMode::Forced));
        }
        Ok(reposition_appbar(
            self.window,
            placement,
            RepositionMode::Forced,
        ))
    }
}

/// Register `window` as an appbar and reserve screen space on `edge`, sized to
/// `placement`, the window reaching `overhang` pixels past it. The desired
/// rectangle is negotiated against existing appbars. With `hides`, a bar about
/// to hide registers and reserves nothing, so no window moves for it and back.
pub fn reserve_appbar_space(
    window: &Window,
    edge: DockEdge,
    (placement, overhang): (ScreenRectangle, i32),
    hides: bool,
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
        auto_hide: None,
        slotless: hides,
        overhang,
    };
    if let Some(state) = window_state_mut(raw) {
        state.appbar = Some(stored);
    }
    if !hides {
        reposition_appbar(raw, stored, RepositionMode::Forced);
    }
    // A bar built while a fullscreen window covers its screen starts aside.
    follow_fullscreen(window.handle(), false);

    Ok(AppbarReservation { window: raw })
}

// ###################
// # Shell callbacks #
// ###################

thread_local! {
    /// Set while the caller holds the posted re-asserts back.
    static REASSERTS_HELD: Cell<bool> = const { Cell::new(false) };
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
/// bar, so two appbars that disagree cannot answer each other forever. The
/// shell's report of a fullscreen window opening or closing only asks for a
/// new decision: the bar's own screen is read again, then the app follows
/// every bar.
pub(super) fn handle_appbar_callback(window: HWND, wparam: WPARAM) {
    let Some(state) = window_state_mut(window) else {
        return;
    };
    if state.appbar.is_none() {
        return;
    }
    match wparam.0 as u32 {
        ABN_POSCHANGED => {
            note_position_changed();
            note_system_event(SystemEvent::AppbarLayout);
            with_current_handler(|_| {});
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
            follow_fullscreen(WindowHandle::from_raw(window), false);
            note_system_event(SystemEvent::FullscreenChanged);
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
    // A bar that pops out reserves nothing, so it has nothing to re-assert.
    if let Some(placement) = placement.filter(AppbarPlacement::reserves) {
        reposition_appbar(window, placement, RepositionMode::IfChanged);
    }
}

/// Tell the shell a registered appbar's window moved or changed z-order, as the
/// appbar contract asks on every `WM_WINDOWPOSCHANGED`. A region change sends one
/// too, though nothing moved: it is not told, so it never waits on the shell.
pub(super) fn report_appbar_moved(window: HWND) {
    let tells = window_state_mut(window).is_some_and(|state| state.appbar.is_some() && !state.region_changing);
    if !tells {
        return;
    }
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: window,
        ..Default::default()
    };
    appbar_message(ABM_WINDOWPOSCHANGED, &mut data);
}
