//! Mouse decoding: a mouse message becomes a `MouseEvent`, with the capture
//! and leave tracking it calls for. Any button press takes the capture, so its
//! release arrives here even off the window; the capture is released only when
//! the last button comes up, and only after that release was delivered, so the
//! capture loss our own release causes always follows the drop it ends.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    WM_CAPTURECHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP,
};

// -- Crate Imports --
use super::input::{MouseButton, MouseEvent, PhysicalPoint};
use super::window::{arm_mouse_leave_tracking, capture_mouse, disarm_mouse_leave_tracking};

/// `WM_MOUSELEAVE`, defined locally. Its `windows` binding lives behind a
/// UI-controls feature this crate does not pull in, while the value itself is a
/// stable part of the Win32 message ABI the window procedure receives.
pub(super) const WM_MOUSELEAVE: u32 = 0x02A3;

// The button bits of a mouse message's `wParam`, defined locally: their
// bindings need a feature this crate does not pull in.
const MK_LBUTTON: usize = 0x0001;
const MK_RBUTTON: usize = 0x0002;
const MK_MBUTTON: usize = 0x0010;

/// What a mouse message delivers, and whether the capture goes after it.
pub(super) struct DecodedMouse {
    pub(super) event: Option<MouseEvent>,
    pub(super) release_capture_after: bool,
}

/// Whether `message` is one this module decodes.
pub(super) fn is_mouse_message(message: u32) -> bool {
    matches!(
        message,
        WM_MOUSEMOVE
            | WM_LBUTTONDOWN
            | WM_RBUTTONDOWN
            | WM_MBUTTONDOWN
            | WM_LBUTTONUP
            | WM_RBUTTONUP
            | WM_MBUTTONUP
            | WM_MOUSEWHEEL
            | WM_MOUSELEAVE
            | WM_CAPTURECHANGED
    )
}

/// Decode one mouse message, arming leave tracking on a move and taking the
/// capture on a press.
pub(super) fn decode_mouse_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> DecodedMouse {
    let position = mouse_position_from(lparam);
    let only = |event| DecodedMouse {
        event: Some(event),
        release_capture_after: false,
    };
    match message {
        WM_MOUSEMOVE => {
            arm_mouse_leave_tracking(window);
            only(MouseEvent::Moved { position })
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            capture_mouse(window);
            only(MouseEvent::Pressed {
                button: button_of(message),
                position,
            })
        }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => DecodedMouse {
            event: Some(MouseEvent::Released {
                button: button_of(message),
                position,
            }),
            release_capture_after: wparam.0 & (MK_LBUTTON | MK_RBUTTON | MK_MBUTTON) == 0,
        },
        WM_MOUSEWHEEL => only(MouseEvent::Wheel {
            // The signed movement is the high word of `wparam`.
            delta: (wparam.0 >> 16) as i16 as i32,
            position,
        }),
        WM_MOUSELEAVE => {
            disarm_mouse_leave_tracking(window);
            only(MouseEvent::Exited)
        }
        // `lparam` names the window gaining the capture; losing it to
        // ourselves is no loss.
        WM_CAPTURECHANGED if lparam.0 as *mut core::ffi::c_void != window.0 => {
            only(MouseEvent::CaptureLost)
        }
        _ => DecodedMouse {
            event: None,
            release_capture_after: false,
        },
    }
}

fn button_of(message: u32) -> MouseButton {
    match message {
        WM_RBUTTONDOWN | WM_RBUTTONUP => MouseButton::Right,
        WM_MBUTTONDOWN | WM_MBUTTONUP => MouseButton::Middle,
        _ => MouseButton::Left,
    }
}

/// Decode a mouse message's position from `lparam`. The coordinates are signed
/// 16-bit and go negative under a capture-drag or across a multi-monitor virtual
/// desktop, so each is sign-extended, unlike the unsigned dimensions carried by
/// `WM_SIZE`.
fn mouse_position_from(lparam: LPARAM) -> PhysicalPoint {
    PhysicalPoint {
        x: (lparam.0 & 0xFFFF) as i16 as i32,
        y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
    }
}
