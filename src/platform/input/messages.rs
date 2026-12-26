//! The window procedure's input arms: mouse and wheel messages, command keys
//! going down and up, and typed characters, each decoded into the safe input
//! vocabulary and handed to the event handler, and the pointer's shape.

// -- Std Imports --
use std::cell::Cell;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT;
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, WM_CHAR, WM_KEYDOWN, WM_KEYUP, WM_SETCURSOR, WM_SYSKEYDOWN,
};

// -- Crate Imports --
use super::{Key, KeyEvent, KeyModifiers};
use super::super::input_styles::note_first_hit_test;
use super::super::mouse_activation::settle_click_activation;
use super::click_trace::{trace_focus_message, trace_mouse_message, trace_press_activation};
use super::MouseEvent;
use super::key_capture::handle_captured_key;
use super::key_decode::{
    decode_key_down, decode_key_up, decode_overlay_key_down, decode_settings_key_up, decode_overlay_key_up, decode_shift, decode_system_key_down,
};
use super::super::message_loop::with_current_handler;
use super::mouse_decode::{decode_mouse_message, is_mouse_message};
use super::pointer_shape::answer_set_cursor;
use super::super::window::WindowHandle;
use super::super::window_roles::WindowRole;
use super::super::window_state::{release_mouse_capture, window_role};

thread_local! {
    /// The first half of a character past the basic plane, until its second
    /// half arrives.
    static PENDING_HIGH_SURROGATE: Cell<Option<u32>> = const { Cell::new(None) };
    /// Whether the key of the last typed character was down already.
    static TYPED_KEY_HELD: Cell<bool> = const { Cell::new(false) };
}

/// Whether `wparam` is Shift going down or up in a window of the settings
/// role, which is the only kind that hears it.
fn shift_follower(window: HWND, wparam: WPARAM) -> bool {
    wparam.0 == usize::from(VK_SHIFT.0) && window_role(window) == Some(WindowRole::Settings)
}

/// Answer `message` when it is input, or `None` to leave it to the other arms.
pub(in crate::platform) fn handle_input_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    note_first_hit_test(window, message);
    if let Some(result) = handle_captured_key(window, message, wparam, lparam) {
        return Some(result);
    }
    if message == WM_SETCURSOR {
        return answer_set_cursor(window, lparam);
    }
    trace_focus_message(window, message, wparam, lparam);
    if is_mouse_message(message) {
        let mut decoded = decode_mouse_message(window, message, wparam, lparam);
        trace_mouse_message(window, message, lparam, decoded.release_capture_after);
        if let Some(MouseEvent::Pressed { front, .. }) = decoded.event.as_mut() {
            // A press on a bar disarms the bars and learns the shell surface
            // its click took the foreground from.
            *front = settle_click_activation(window);
            trace_press_activation(window, *front);
        }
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
        WM_KEYDOWN if window_role(window) == Some(WindowRole::Overlay) => {
            decode_overlay_key_down(wparam.0 as u16, lparam.0)
        }
        WM_KEYDOWN if shift_follower(window, wparam) => decode_shift(wparam.0 as u16, lparam.0, true),
        WM_KEYDOWN => decode_key_down(wparam.0 as u16, lparam.0),
        // Every Alt chord this does not take keeps its default, so Alt+F4 still
        // closes.
        WM_SYSKEYDOWN => decode_system_key_down(
            wparam.0 as u16,
            lparam.0,
            window_role(window) == Some(WindowRole::Settings),
        ),
        WM_KEYUP if window_role(window) == Some(WindowRole::Overlay) => decode_overlay_key_up(wparam.0 as u16),
        WM_KEYUP if shift_follower(window, wparam) => decode_shift(wparam.0 as u16, lparam.0, false),
        WM_KEYUP if window_role(window) == Some(WindowRole::Settings) => decode_settings_key_up(wparam.0 as u16),
        WM_KEYUP => decode_key_up(wparam.0 as u16),
        WM_CHAR => {
            deliver_typed_character(window, (wparam, lparam));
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
/// query the moment one is pressed. A character past the basic plane arrives
/// as two surrogates, one message each: the first waits for the second.
fn deliver_typed_character(window: HWND, (wparam, lparam): (WPARAM, LPARAM)) {
    let code_unit = wparam.0 as u32;
    if code_unit < 0x20 || code_unit == 0x7F {
        return;
    }
    // Bit 30 of `lparam` is the key's previous state: clear, it is a fresh press.
    let held = lparam.0 & (1 << 30) != 0;
    TYPED_KEY_HELD.with(|typed| typed.set(held));
    if !held && window_role(window) == Some(WindowRole::Settings) {
        with_current_handler(|handler| {
            let event = KeyEvent::Pressed { key: Key::Typing, modifiers: KeyModifiers::default(), repeat: false };
            handler.on_key_input(WindowHandle::from_raw(window), event);
        });
    }
    let pending = PENDING_HIGH_SURROGATE.with(|pending| pending.take());
    if let Some(character) = assemble_character(pending, code_unit, &mut |high| {
        PENDING_HIGH_SURROGATE.with(|pending| pending.set(Some(high)));
    }) {
        with_current_handler(|handler| {
            handler.on_key_input(
                WindowHandle::from_raw(window),
                KeyEvent::Character(character),
            );
        });
    }
}

/// Whether the key of the character being handled was down already: the
/// keyboard repeats it.
pub fn typed_key_is_held() -> bool {
    TYPED_KEY_HELD.with(Cell::get)
}

/// The character `code_unit` completes, given the high surrogate `pending`
/// before it. A high surrogate is handed to `keep` to wait for its pair; a
/// low one with no high before it is dropped, as is a high one left waiting
/// when anything else arrives.
fn assemble_character(
    pending: Option<u32>,
    code_unit: u32,
    keep: &mut dyn FnMut(u32),
) -> Option<char> {
    match code_unit {
        0xD800..=0xDBFF => {
            keep(code_unit);
            None
        }
        0xDC00..=0xDFFF => {
            let high = pending?;
            char::from_u32(0x10000 + ((high - 0xD800) << 10) + (code_unit - 0xDC00))
        }
        _ => char::from_u32(code_unit),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::assemble_character;

    fn assembled(pending: Option<u32>, code_unit: u32) -> (Option<char>, Option<u32>) {
        let mut kept = None;
        let character = assemble_character(pending, code_unit, &mut |high| kept = Some(high));
        (character, kept)
    }

    #[test]
    fn a_surrogate_pair_makes_one_character() {
        assert_eq!(assembled(None, 0xD83D), (None, Some(0xD83D)));
        assert_eq!(assembled(Some(0xD83D), 0xDE00), (Some('\u{1F600}'), None));
    }

    #[test]
    fn a_lone_low_surrogate_is_dropped_and_a_lone_high_one_gives_way() {
        assert_eq!(assembled(None, 0xDE00), (None, None));
        assert_eq!(assembled(Some(0xD83D), u32::from('a')), (Some('a'), None));
    }
}
