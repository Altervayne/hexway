//! Keyboard decoding: a `WM_KEYDOWN` becomes a command key with the modifiers
//! held at the time of that message and whether it is an auto-repeat, or
//! nothing, so the keystroke goes on to produce its character; a `WM_KEYUP`
//! becomes the command key coming up. A `WM_SYSKEYDOWN` (Alt held, or F10) is
//! a command only for the few chords Start edits with: Alt+Shift with an
//! arrow, and Shift+F10; every other one keeps its default processing, so
//! Alt+F4 still closes. The decision itself is a pure function of the virtual
//! key and the modifiers.

// -- Windows Imports --
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_ADD, VK_APPS, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END,
    VK_ESCAPE, VK_F2, VK_F3, VK_F10, VK_HOME, VK_INSERT, VK_LEFT, VK_MENU, VK_NEXT, VK_OEM_MINUS, VK_OEM_PLUS,
    VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_SUBTRACT, VK_TAB, VK_UP,
};

// -- Crate Imports --
use super::{Key, KeyEvent, KeyModifiers};

/// The modifiers held as of the message being processed.
fn held_modifiers() -> KeyModifiers {
    // SAFETY: `GetKeyState` reads this thread's key state as of the message
    // being processed; it touches no memory we own.
    let held = |key: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key.0)) } < 0;
    KeyModifiers {
        shift: held(VK_SHIFT),
        control: held(VK_CONTROL),
        alt: held(VK_MENU),
    }
}

/// Whether Shift is held as of the message being processed: for a typed
/// character, the Shift of that keystroke.
pub fn shift_held() -> bool {
    held_modifiers().shift
}

/// The modifiers held as of the message being processed: for a pointer
/// move, which carries none of its own.
pub fn modifiers_held() -> KeyModifiers {
    held_modifiers()
}

/// Whether Space is held as of the message being processed: a pointer move
/// reads it, since Space types a character and comes as no command key.
pub fn space_held() -> bool {
    // SAFETY: `GetKeyState` reads this thread's key state as of the message
    // being processed; it touches no memory we own.
    unsafe { GetKeyState(i32::from(VK_SPACE.0)) < 0 }
}

/// Decode a `WM_KEYDOWN`'s virtual key, reading the modifiers as they were when
/// this message was posted. Bit 30 of its `lparam` marks an auto-repeat: the
/// key was already down.
pub(in crate::platform) fn decode_key_down(virtual_key: u16, lparam: isize) -> Option<KeyEvent> {
    let modifiers = held_modifiers();
    let key = command_key(virtual_key, modifiers)?;
    Some(KeyEvent::Pressed {
        key,
        modifiers,
        repeat: is_auto_repeat(lparam),
    })
}

/// Decode a `WM_SYSKEYDOWN`: one of Start's Alt chords, Alt with an arrow in
/// the settings window (`alt_arrows`), or nothing, so the keystroke keeps its
/// default processing.
pub(in crate::platform) fn decode_system_key_down(
    virtual_key: u16,
    lparam: isize,
    alt_arrows: bool,
) -> Option<KeyEvent> {
    let modifiers = held_modifiers();
    let key = system_command_key(virtual_key, modifiers, alt_arrows)?;
    Some(KeyEvent::Pressed {
        key,
        modifiers,
        repeat: is_auto_repeat(lparam),
    })
}

/// Shift on its own going down (`down`) or up, for a window that follows it;
/// any other key is `None`.
pub(in crate::platform) fn decode_shift(virtual_key: u16, lparam: isize, down: bool) -> Option<KeyEvent> {
    if virtual_key != VK_SHIFT.0 {
        return None;
    }
    Some(match down {
        true => KeyEvent::Pressed { key: Key::Shift, modifiers: held_modifiers(), repeat: is_auto_repeat(lparam) },
        false => KeyEvent::Released { key: Key::Shift },
    })
}

/// Decode a `WM_KEYDOWN` in a screen tool's overlay: the top row's number
/// keys are commands there by their place, so the ampersand, e-acute and
/// quote keys on AZERTY work as 1 to 3 do, and Ctrl on its own is heard;
/// every other key decodes as anywhere else.
pub(in crate::platform) fn decode_overlay_key_down(virtual_key: u16, lparam: isize) -> Option<KeyEvent> {
    let modifiers = held_modifiers();
    let key = if virtual_key == VK_CONTROL.0 { Some(Key::Control) } else { overlay_digit(virtual_key, modifiers) };
    match key {
        Some(key) => Some(KeyEvent::Pressed { key, modifiers, repeat: is_auto_repeat(lparam) }),
        None => decode_key_down(virtual_key, lparam),
    }
}

/// Decode a `WM_KEYUP` in a screen tool's overlay: Ctrl coming up is heard,
/// every other key as anywhere else.
pub(in crate::platform) fn decode_overlay_key_up(virtual_key: u16) -> Option<KeyEvent> {
    match virtual_key == VK_CONTROL.0 {
        true => Some(KeyEvent::Released { key: Key::Control }),
        false => decode_key_up(virtual_key),
    }
}

/// A top-row number key, with Shift or without; never with Ctrl or Alt,
/// AltGr among them, which type a character on it.
fn overlay_digit(virtual_key: u16, modifiers: KeyModifiers) -> Option<Key> {
    let digit = (0x30..=0x39).contains(&virtual_key) && !modifiers.control && !modifiers.alt;
    digit.then(|| Key::Digit((virtual_key - 0x30) as u8))
}

/// Whether a key-down `lparam` marks an auto-repeat (its previous-state bit).
fn is_auto_repeat(lparam: isize) -> bool {
    lparam & (1 << 30) != 0
}

/// Decode a `WM_KEYUP`'s virtual key: a command key coming up. Chords are
/// commands only while their modifiers are down, so none is reported coming
/// up.
pub(in crate::platform) fn decode_key_up(virtual_key: u16) -> Option<KeyEvent> {
    let key = command_key(virtual_key, KeyModifiers::default())?;
    Some(KeyEvent::Released { key })
}

/// Decode a `WM_KEYUP` in a settings role window: Space coming up is heard
/// too, though it is a command only with Ctrl, since a recording's editor
/// acts on a press of it when it comes up; every other key as anywhere else.
pub(in crate::platform) fn decode_settings_key_up(virtual_key: u16) -> Option<KeyEvent> {
    match virtual_key == VK_SPACE.0 {
        true => Some(KeyEvent::Released { key: Key::Space }),
        false => decode_key_up(virtual_key),
    }
}

/// The command a virtual key stands for. A letter, Space, Plus and Minus are
/// commands only with Ctrl and without Alt: AltGr arrives as Ctrl+Alt, and
/// AltGr with a key types a character. Anything unlisted is text.
pub(in crate::platform) fn command_key(virtual_key: u16, modifiers: KeyModifiers) -> Option<Key> {
    let chord = modifiers.control && !modifiers.alt;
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
        VK_INSERT => Key::Insert,
        VK_F2 => Key::F2,
        VK_F3 => Key::F3,
        VK_APPS => Key::Apps,
        VK_SPACE if chord => Key::Space,
        VK_OEM_PLUS | VK_ADD if chord => Key::Plus,
        VK_OEM_MINUS | VK_SUBTRACT if chord => Key::Minus,
        // Letters are their own upper-case ASCII codes.
        VIRTUAL_KEY(code @ 0x41..=0x5A) if chord => Key::Letter(code as u8 as char),
        // So are the top row's digits.
        VIRTUAL_KEY(code @ 0x30..=0x39) if chord => Key::ControlDigit((code - 0x30) as u8),
        _ => return None,
    };
    Some(key)
}

/// The command a system key stands for: an arrow with Alt and Shift (or with
/// Alt alone, when `alt_arrows`), or F10 with Shift.
pub(in crate::platform) fn system_command_key(
    virtual_key: u16,
    modifiers: KeyModifiers,
    alt_arrows: bool,
) -> Option<Key> {
    let arrow = modifiers.alt && (modifiers.shift || alt_arrows);
    let key = match VIRTUAL_KEY(virtual_key) {
        VK_UP if arrow => Key::ArrowUp,
        VK_DOWN if arrow => Key::ArrowDown,
        VK_LEFT if arrow => Key::ArrowLeft,
        VK_RIGHT if arrow => Key::ArrowRight,
        VK_F10 if modifiers.shift && !modifiers.alt => Key::F10,
        _ => return None,
    };
    Some(key)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        command_key, decode_key_down, decode_overlay_key_down, decode_overlay_key_up, is_auto_repeat, overlay_digit,
        system_command_key,
    };
    use crate::platform::input::{Key, KeyEvent, KeyModifiers};

    const NONE: KeyModifiers = KeyModifiers {
        shift: false,
        control: false,
        alt: false,
    };
    const CONTROL: KeyModifiers = KeyModifiers {
        control: true,
        ..NONE
    };
    const ALT_GR: KeyModifiers = KeyModifiers {
        control: true,
        alt: true,
        ..NONE
    };

    #[test]
    fn a_chord_is_a_command_only_with_control_and_without_alt() {
        assert_eq!(command_key(0x41, CONTROL), Some(Key::Letter('A')));
        // AltGr arrives as Ctrl+Alt: AltGr+A, AltGr+Space and AltGr+'+' stay text.
        assert_eq!(command_key(0x41, ALT_GR), None);
        assert_eq!(command_key(0x20, ALT_GR), None);
        assert_eq!(command_key(0xBB, ALT_GR), None);
        assert_eq!(command_key(0x41, NONE), None);
        assert_eq!(command_key(0x5A, CONTROL), Some(Key::Letter('Z')));
        assert_eq!(command_key(0x20, CONTROL), Some(Key::Space));
        assert_eq!(command_key(0x20, NONE), None);
        assert_eq!(command_key(0xBB, CONTROL), Some(Key::Plus));
        assert_eq!(command_key(0x6D, CONTROL), Some(Key::Minus));
        assert_eq!(command_key(0x30, CONTROL), Some(Key::ControlDigit(0)));
        assert_eq!(command_key(0x31, CONTROL), Some(Key::ControlDigit(1)));
        assert_eq!(command_key(0x31, ALT_GR), None, "AltGr types a character on a number key");
    }

    #[test]
    fn an_overlay_reads_the_top_row_by_place_whatever_the_layout_types() {
        // VK_1 to VK_3: 1 2 3 on QWERTY, ampersand, e-acute and quote on
        // AZERTY, with Shift or not.
        assert_eq!(overlay_digit(0x31, NONE), Some(Key::Digit(1)));
        assert_eq!(overlay_digit(0x33, KeyModifiers { shift: true, ..NONE }), Some(Key::Digit(3)));
        assert_eq!(overlay_digit(0x30, NONE), Some(Key::Digit(0)));
        assert_eq!(overlay_digit(0x32, ALT_GR), None, "AltGr types a character there");
        assert_eq!(overlay_digit(0x32, CONTROL), None);
        assert_eq!(overlay_digit(0x61, NONE), None, "the number pad is not the top row");
        assert_eq!(command_key(0x31, NONE), None, "anywhere else a number key is text");
    }

    #[test]
    fn ctrl_on_its_own_is_heard_in_an_overlay_going_down_and_up_and_nowhere_else() {
        assert!(matches!(decode_overlay_key_down(0x11, 0), Some(KeyEvent::Pressed { key: Key::Control, .. })));
        assert!(matches!(decode_overlay_key_down(0x11, 0x4000_0000), Some(KeyEvent::Pressed { repeat: true, .. })));
        assert_eq!(decode_overlay_key_up(0x11), Some(KeyEvent::Released { key: Key::Control }));
        assert_eq!(decode_overlay_key_up(0x1B), Some(KeyEvent::Released { key: Key::Escape }), "other keys read as ever");
        assert_eq!(decode_key_down(0x11, 0), None, "a window that is no overlay hears no Ctrl alone");
    }

    #[test]
    fn an_input_method_s_processing_key_is_no_command_so_its_enter_never_reads_as_enter() {
        // VK_PROCESSKEY: what a key down reports while an input method composes.
        assert_eq!(command_key(0xE5, NONE), None);
        assert_eq!(command_key(0xE5, CONTROL), None);
        assert_eq!(decode_key_down(0xE5, 0x001C_0001), None, "the confirming Enter goes on to the input method");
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
        assert_eq!(command_key(0x1B, NONE), Some(Key::Escape));
        assert_eq!(command_key(0x09, CONTROL), Some(Key::Tab));
        assert_eq!(command_key(0x21, NONE), Some(Key::PageUp));
        assert_eq!(command_key(0x22, NONE), Some(Key::PageDown));
        assert_eq!(command_key(0x2E, NONE), Some(Key::Delete));
        assert_eq!(command_key(0x71, NONE), Some(Key::F2));
        assert_eq!(command_key(0x5D, NONE), Some(Key::Apps));
        assert_eq!(command_key(0x31, CONTROL), Some(Key::ControlDigit(1)));
        assert_eq!(command_key(0x31, NONE), None);
    }

    #[test]
    fn only_starts_alt_chords_leave_the_system_keys_default() {
        let alt_shift = KeyModifiers {
            shift: true,
            alt: true,
            ..NONE
        };
        let shift = KeyModifiers {
            shift: true,
            ..NONE
        };
        let alt = KeyModifiers { alt: true, ..NONE };
        assert_eq!(system_command_key(0x27, alt_shift, false), Some(Key::ArrowRight));
        assert_eq!(system_command_key(0x27, alt, false), None);
        assert_eq!(system_command_key(0x79, shift, false), Some(Key::F10));
        // Alt+F4 stays the system's close.
        assert_eq!(system_command_key(0x73, alt, false), None);
        assert_eq!(system_command_key(0x79, NONE, false), None);
        assert_eq!(system_command_key(0x26, alt, true), Some(Key::ArrowUp));
    }
}
