//! The window procedure's input arms: mouse and wheel messages, command keys
//! going down and up, and typed characters, each decoded into the safe input
//! vocabulary and handed to the event handler.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, WM_CHAR, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
};

// -- Crate Imports --
use super::input::KeyEvent;
use super::key_decode::{decode_key_down, decode_key_up, decode_system_key_down};
use super::message_loop::with_current_handler;
use super::mouse_decode::{decode_mouse_message, is_mouse_message};
use super::window::WindowHandle;
use super::window_state::release_mouse_capture;

/// Answer `message` when it is input, or `None` to leave it to the other arms.
pub(super) fn handle_input_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    if is_mouse_message(message) {
        let decoded = decode_mouse_message(window, message, wparam, lparam);
        if let Some(event) = decoded.event {
            with_current_handler(|handler| {
                handler.on_mouse_input(WindowHandle::from_raw(window), event);
            });
        }
        // After the release is delivered, so the capture loss it causes
        // follows the drop it ends.
        if decoded.release_capture_after {
            release_mouse_capture();
        }
        return Some(LRESULT(0));
    }
    let key = match message {
        WM_KEYDOWN => decode_key_down(wparam.0 as u16, lparam.0),
        // Every Alt chord this does not take keeps its default, so Alt+F4 still
        // closes.
        WM_SYSKEYDOWN => decode_system_key_down(wparam.0 as u16, lparam.0),
        WM_KEYUP => decode_key_up(wparam.0 as u16),
        WM_CHAR => {
            deliver_typed_character(window, wparam);
            return Some(LRESULT(0));
        }
        _ => return None,
    };
    Some(match key {
        Some(event) => {
            with_current_handler(|handler| {
                handler.on_key_input(WindowHandle::from_raw(window), event);
            });
            LRESULT(0)
        }
        // Not a command key: default processing lets `TranslateMessage`'s
        // `WM_CHAR` carry its character.
        // SAFETY: default processing for a key this arm does not take.
        None => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    })
}

/// Hand a printable typed character to the handler. `TranslateMessage` also
/// emits a `WM_CHAR` for Enter, Esc, Backspace, Tab, and every Ctrl+letter chord,
/// whose code units are C0 controls (< 0x20) or DEL (0x7F). Those keys are
/// commands handled on `WM_KEYDOWN`, so letting them through would corrupt the
/// query the moment one is pressed. A lone surrogate decodes to `None` and is
/// dropped.
fn deliver_typed_character(window: HWND, wparam: WPARAM) {
    let code_unit = wparam.0 as u32;
    if code_unit < 0x20 || code_unit == 0x7F {
        return;
    }
    if let Some(character) = char::from_u32(code_unit) {
        with_current_handler(|handler| {
            handler.on_key_input(
                WindowHandle::from_raw(window),
                KeyEvent::Character(character),
            );
        });
    }
}
