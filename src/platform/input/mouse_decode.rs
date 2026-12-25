//! Mouse decoding: a mouse message becomes a `MouseEvent`, with the capture
//! and leave tracking it calls for. Any button press takes the capture, so its
//! release arrives here even off the window; the capture is released only when
//! the last button comes up, and only after that release was delivered, so the
//! capture loss our own release causes always follows the drop it ends.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_MENU};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageExtraInfo, WM_CAPTURECHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP,
};

// -- Crate Imports --
use super::{MouseButton, MouseEvent, PhysicalPoint, PointerKind, PointerModifiers};
use super::super::window_state::{arm_mouse_leave_tracking, capture_mouse, disarm_mouse_leave_tracking};

/// `WM_MOUSELEAVE`, defined locally. Its `windows` binding lives behind a
/// UI-controls feature this crate does not pull in, while the value itself is a
/// stable part of the Win32 message ABI the window procedure receives.
pub(in crate::platform) const WM_MOUSELEAVE: u32 = 0x02A3;

// The button and modifier bits of a mouse message's `wParam`, defined
// locally: their bindings need a feature this crate does not pull in.
const MK_LBUTTON: usize = 0x0001;
const MK_RBUTTON: usize = 0x0002;
const MK_SHIFT: usize = 0x0004;
const MK_CONTROL: usize = 0x0008;
const MK_MBUTTON: usize = 0x0010;

// The documented signature `GetMessageExtraInfo` carries on a mouse message
// the system made from a pen or a finger, and the bit that says a finger.
const PEN_OR_TOUCH_MASK: usize = 0xFFFF_FF00;
const PEN_OR_TOUCH_SIGNATURE: usize = 0xFF51_5700;
const TOUCH_BIT: usize = 0x80;

/// What a mouse message delivers, and whether the capture goes after it.
pub(in crate::platform) struct DecodedMouse {
    pub(in crate::platform) event: Option<MouseEvent>,
    pub(in crate::platform) release_capture_after: bool,
}

/// Whether `message` is one this module decodes.
pub(in crate::platform) fn is_mouse_message(message: u32) -> bool {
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
pub(in crate::platform) fn decode_mouse_message(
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
                modifiers: modifiers_of(wparam.0),
                kind: pointer_kind(),
                front: None,
            })
        }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => DecodedMouse {
            event: Some(MouseEvent::Released {
                button: button_of(message),
                position,
                modifiers: modifiers_of(wparam.0),
            }),
            release_capture_after: wparam.0 & (MK_LBUTTON | MK_RBUTTON | MK_MBUTTON) == 0,
        },
        WM_MOUSEWHEEL => only(MouseEvent::Wheel {
            // The signed movement is the high word of `wparam`.
            delta: (wparam.0 >> 16) as i16 as i32,
            // A wheel message alone carries its point in screen coordinates.
            position: relative_to(position, client_origin(window)),
            modifiers: modifiers_of(wparam.0),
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

/// The modifiers a mouse message carries: Shift and Ctrl from its `wparam`,
/// Alt from the key state as of the message.
fn modifiers_of(wparam: usize) -> PointerModifiers {
    // SAFETY: reads this thread's key state as of the message being processed.
    let alt = unsafe { GetKeyState(i32::from(VK_MENU.0)) } < 0;
    PointerModifiers {
        shift: wparam & MK_SHIFT != 0,
        control: wparam & MK_CONTROL != 0,
        alt,
    }
}

/// What made the mouse message being processed.
fn pointer_kind() -> PointerKind {
    // SAFETY: a parameterless query about the message being processed.
    let information = unsafe { GetMessageExtraInfo() }.0 as usize;
    kind_from_extra_information(information)
}

/// Whether a finger made the mouse message being handled.
pub fn input_is_touch() -> bool {
    pointer_kind() == PointerKind::Touch
}

fn kind_from_extra_information(information: usize) -> PointerKind {
    if information & PEN_OR_TOUCH_MASK != PEN_OR_TOUCH_SIGNATURE {
        PointerKind::Mouse
    } else if information & TOUCH_BIT != 0 {
        PointerKind::Touch
    } else {
        PointerKind::Pen
    }
}

fn button_of(message: u32) -> MouseButton {
    match message {
        WM_RBUTTONDOWN | WM_RBUTTONUP => MouseButton::Right,
        WM_MBUTTONDOWN | WM_MBUTTONUP => MouseButton::Middle,
        _ => MouseButton::Left,
    }
}

/// Where `window`'s client area starts on the screen.
fn client_origin(window: HWND) -> PhysicalPoint {
    let mut origin = POINT { x: 0, y: 0 };
    // SAFETY: maps one point for a window this thread owns.
    let _ = unsafe { ClientToScreen(window, &mut origin) };
    PhysicalPoint {
        x: origin.x,
        y: origin.y,
    }
}

impl crate::platform::WindowHandle {
    /// Where this window's client area starts on the screen, in physical
    /// pixels, read at the call.
    pub fn client_origin(self) -> PhysicalPoint {
        client_origin(self.hwnd())
    }
}

/// A screen point relative to a client area that starts at `origin`.
fn relative_to(screen: PhysicalPoint, origin: PhysicalPoint) -> PhysicalPoint {
    PhysicalPoint {
        x: screen.x - origin.x,
        y: screen.y - origin.y,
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{kind_from_extra_information, relative_to};
    use crate::platform::input::{PhysicalPoint, PointerKind};

    #[test]
    fn the_extra_information_tells_a_finger_and_a_pen_from_a_mouse() {
        assert_eq!(kind_from_extra_information(0), PointerKind::Mouse);
        assert_eq!(kind_from_extra_information(0xFF51_5780), PointerKind::Touch);
        assert_eq!(kind_from_extra_information(0xFF51_5701), PointerKind::Pen);
        assert_eq!(kind_from_extra_information(0x1234_5680), PointerKind::Mouse);
    }

    #[test]
    fn a_wheel_point_on_any_screen_lands_in_client_coordinates() {
        let point = |x, y| PhysicalPoint { x, y };
        assert_eq!(relative_to(point(1950, 1060), point(1920, 1032)), point(30, 28));
        // A screen left of or above the primary one starts at negative coordinates.
        assert_eq!(relative_to(point(-1890, -20), point(-1920, -48)), point(30, 28));
        assert_eq!(relative_to(point(5, 5), point(0, 0)), point(5, 5));
    }
}
