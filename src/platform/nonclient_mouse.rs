//! The pointer over the settings window's caption. The hit test answers the
//! caption and its buttons as non-client, so the pointer arrives there as
//! `WM_NC*` messages in screen coordinates; they are decoded into the same
//! `MouseEvent`s the client area sends, in client coordinates, so the caption
//! buttons hover and press like any control. A press on a button is answered
//! here and takes the capture, so its release arrives as an ordinary client
//! release; the default processing would run its own legacy button tracking
//! and paint the system's buttons over Hexway's. Presses on the caption
//! itself keep their default processing: the move loop, the double-click
//! maximize, the window menu.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::WindowsAndMessaging::{
    WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE,
};

// -- Crate Imports --
use super::input::{MouseButton, MouseEvent, PhysicalPoint, PointerKind, PointerModifiers};
use super::message_loop::with_current_handler;
use super::window::WindowHandle;
use super::window_frame::button_of_hit;
use super::window_state::{capture_mouse, window_state_mut};

/// Answer a non-client pointer message over the caption, or `None` to leave
/// it to the default processing.
pub(super) fn handle_nonclient_mouse(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    let on_button = button_of_hit(wparam.0 as u32).is_some();
    let event = match message {
        WM_NCMOUSEMOVE => {
            arm_nonclient_leave(window);
            deliver(
                window,
                MouseEvent::Moved {
                    position: client_point(window, lparam),
                },
            );
            // The default processing still runs: it is what keeps the snap
            // layouts flyout answering the maximize button.
            return None;
        }
        WM_NCMOUSELEAVE => {
            if let Some(state) = window_state_mut(window) {
                state.nonclient_leave_armed = false;
            }
            MouseEvent::Exited
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if on_button => {
            capture_mouse(window);
            MouseEvent::Pressed {
                button: MouseButton::Left,
                position: client_point(window, lparam),
                modifiers: PointerModifiers::default(),
                kind: PointerKind::Mouse,
                front: None,
            }
        }
        WM_NCLBUTTONUP if on_button => MouseEvent::Released {
            button: MouseButton::Left,
            position: client_point(window, lparam),
            modifiers: PointerModifiers::default(),
        },
        _ => return None,
    };
    deliver(window, event);
    Some(LRESULT(0))
}

fn deliver(window: HWND, event: MouseEvent) {
    with_current_handler(|handler| {
        handler.on_mouse_input(WindowHandle::from_raw(window), event);
    });
}

/// A non-client message's screen point, in client coordinates.
fn client_point(window: HWND, lparam: LPARAM) -> PhysicalPoint {
    let mut point = POINT {
        x: (lparam.0 & 0xFFFF) as i16 as i32,
        y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
    };
    // SAFETY: a valid window owned by this thread; the point is ours.
    unsafe {
        let _ = ScreenToClient(window, &mut point);
    }
    PhysicalPoint {
        x: point.x,
        y: point.y,
    }
}

/// Ask once for `WM_NCMOUSELEAVE`, so the caption buttons lose their hover
/// when the pointer leaves the window from the caption.
fn arm_nonclient_leave(window: HWND) {
    let Some(state) = window_state_mut(window) else {
        return;
    };
    if state.nonclient_leave_armed {
        return;
    }
    let mut tracking = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE | TME_NONCLIENT,
        hwndTrack: window,
        dwHoverTime: 0,
    };
    // SAFETY: `tracking` is correctly sized and names this window.
    state.nonclient_leave_armed = unsafe { TrackMouseEvent(&mut tracking) }.is_ok();
}
