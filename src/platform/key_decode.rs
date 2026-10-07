//! Keyboard decoding: a `WM_KEYDOWN` becomes a command key with the modifiers
//! held at the time of that message and whether it is an auto-repeat, or
//! nothing, so the keystroke goes on to produce its character; a `WM_KEYUP`
//! becomes the command key coming up. The decision itself is a pure function
//! of the virtual key and the modifiers.

// -- Windows Imports --
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME,
    VK_LEFT, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
};

// -- Crate Imports --
use super::input::{Key, KeyEvent, KeyModifiers};

/// Decode a `WM_KEYDOWN`'s virtual key, reading the modifiers as they were when
/// this message was posted. Bit 30 of its `lparam` marks an auto-repeat: the
/// key was already down.
pub(super) fn decode_key_down(virtual_key: u16, lparam: isize) -> Option<KeyEvent> {
    // SAFETY: `GetKeyState` reads this thread's key state as of the message
    // being processed; it touches no memory we own.
    let held = |key: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key.0)) } < 0;
    let modifiers = KeyModifiers {
        shift: held(VK_SHIFT),
        control: held(VK_CONTROL),
    };
    let key = command_key(virtual_key, modifiers.control, held(VK_MENU))?;
    Some(KeyEvent::Pressed {
        key,
        modifiers,
        repeat: is_auto_repeat(lparam),
    })
}

/// Whether a key-down `lparam` marks an auto-repeat (its previous-state bit).
fn is_auto_repeat(lparam: isize) -> bool {
    lparam & (1 << 30) != 0
}

/// Decode a `WM_KEYUP`'s virtual key: a command key coming up. Letters are
/// commands only while Ctrl is down, so none is reported coming up.
pub(super) fn decode_key_up(virtual_key: u16) -> Option<KeyEvent> {
    let key = command_key(virtual_key, false, false)?;
    Some(KeyEvent::Released { key })
}

/// The command a virtual key stands for. A letter is a command only with Ctrl
/// and without Alt; anything unlisted is text.
pub(super) fn command_key(virtual_key: u16, control: bool, alt: bool) -> Option<Key> {
    let key = match VIRTUAL_KEY(virtual_key) {
        VK_ESCAPE => Key::Escape,
        VK_RETURN => Key::Enter,
        VK_UP => Key::ArrowUp,
        VK_DOWN => Key::ArrowDown,
        VK_LEFT => Key::ArrowLeft,
        VK_RIGHT => Key::ArrowRight,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        VK_TAB => Key::Tab,
        VK_BACK => Key::Backspace,
        VK_DELETE => Key::Delete,
        // Letters are their own upper-case ASCII codes.
        VIRTUAL_KEY(code @ 0x41..=0x5A) if control && !alt => Key::Letter(code as u8 as char),
        _ => return None,
    };
    Some(key)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{command_key, is_auto_repeat};
    use crate::platform::input::Key;

    #[test]
    fn a_letter_is_a_command_only_with_control_and_without_alt() {
        assert_eq!(command_key(0x41, true, false), Some(Key::Letter('A')));
        // AltGr arrives as Ctrl+Alt: AltGr+A stays a character.
        assert_eq!(command_key(0x41, true, true), None);
        assert_eq!(command_key(0x41, false, false), None);
        assert_eq!(command_key(0x5A, true, false), Some(Key::Letter('Z')));
    }

    #[test]
    fn a_key_already_down_is_an_auto_repeat() {
        // A first press: repeat count 1, scan code 0x1C (Enter).
        assert!(!is_auto_repeat(0x001C_0001));
        // The same key held: the previous-state bit is set.
        assert!(is_auto_repeat(0x401C_0001));
    }

    #[test]
    fn the_command_keys_decode_with_or_without_modifiers() {
        assert_eq!(command_key(0x1B, false, false), Some(Key::Escape));
        assert_eq!(command_key(0x09, true, false), Some(Key::Tab));
        assert_eq!(command_key(0x21, false, false), Some(Key::PageUp));
        assert_eq!(command_key(0x22, false, false), Some(Key::PageDown));
        assert_eq!(command_key(0x2E, false, false), Some(Key::Delete));
        assert_eq!(command_key(0x20, false, false), None);
        assert_eq!(command_key(0x31, true, false), None);
    }
}
