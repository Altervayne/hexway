//! The modifiers of the hotkey that opened Start, still held after it did.
//! Until each comes up, a printable key pressed in Start types its plain
//! character, as if that modifier were up: Ctrl+Shift+Space then N searches
//! for "n" rather than pressing Ctrl+Shift+N. A modifier released and pressed
//! again is a real modifier, so Ctrl+V pastes. AltGr is never stripped, so
//! AltGr+E still types its euro sign. The chord is noted when the hotkey fires,
//! or when a pick on the quick ring opens Start with its shortcut still held,
//! and forgotten whenever Start hides, loses activation, or opens any other
//! way.

// -- Std Imports --
use std::cell::Cell;

// -- Windows Imports --
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardState, MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN, ToUnicode,
    VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL,
    VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP};

// -- Crate Imports --
use super::input::KeyModifiers;
use super::input::key_decode::command_key;
use crate::config::HotkeyChord;

thread_local! {
    static HELD: Cell<ChordModifiers> = const { Cell::new(ChordModifiers::NONE) };
}

// ###################
// # Chord modifiers #
// ###################

/// Which of the hotkey's modifiers are still held from the hotkey press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ChordModifiers {
    control: bool,
    shift: bool,
    alt: bool,
    windows: bool,
}

impl ChordModifiers {
    const NONE: ChordModifiers = ChordModifiers {
        control: false,
        shift: false,
        alt: false,
        windows: false,
    };

    /// The modifiers a `WM_HOTKEY` names in the low word of its `lparam`.
    fn from_hotkey(flags: u32) -> ChordModifiers {
        let has = |modifier: u32| flags & modifier != 0;
        ChordModifiers {
            control: has(MOD_CONTROL.0),
            shift: has(MOD_SHIFT.0),
            alt: has(MOD_ALT.0),
            windows: has(MOD_WIN.0),
        }
    }

    fn from_chord(chord: HotkeyChord) -> ChordModifiers {
        ChordModifiers { control: chord.control, shift: chord.shift, alt: chord.alt, windows: false }
    }

    /// Without the modifier `virtual_key` names, which came up.
    fn without_released(self, virtual_key: VIRTUAL_KEY) -> ChordModifiers {
        let mut held = self;
        match virtual_key {
            VK_CONTROL | VK_LCONTROL | VK_RCONTROL => held.control = false,
            VK_SHIFT | VK_LSHIFT | VK_RSHIFT => held.shift = false,
            VK_MENU | VK_LMENU | VK_RMENU => held.alt = false,
            VK_LWIN | VK_RWIN => held.windows = false,
            _ => {}
        }
        held
    }

    /// Only the modifiers `is_down` still reports down.
    fn still_down(self, is_down: impl Fn(VIRTUAL_KEY) -> bool) -> ChordModifiers {
        ChordModifiers {
            control: self.control && is_down(VK_CONTROL),
            shift: self.shift && is_down(VK_SHIFT),
            alt: self.alt && is_down(VK_MENU),
            windows: self.windows && (is_down(VK_LWIN) || is_down(VK_RWIN)),
        }
    }

    fn any(self) -> bool {
        self.control || self.shift || self.alt || self.windows
    }

    /// The virtual keys a keyboard state holds these modifiers under.
    fn keys(self) -> Vec<VIRTUAL_KEY> {
        let mut keys = Vec::new();
        if self.control {
            keys.extend([VK_CONTROL, VK_LCONTROL, VK_RCONTROL]);
        }
        if self.shift {
            keys.extend([VK_SHIFT, VK_LSHIFT, VK_RSHIFT]);
        }
        if self.alt {
            keys.extend([VK_MENU, VK_LMENU, VK_RMENU]);
        }
        if self.windows {
            keys.extend([VK_LWIN, VK_RWIN]);
        }
        keys
    }
}

/// A keyboard state with `held`'s modifiers up and every other key as it is.
/// AltGr arrives as Right Alt with a synthetic Ctrl, so while Right Alt is
/// down the Ctrl and Alt keys stay as they are.
fn with_chord_up(mut state: [u8; 256], held: ChordModifiers) -> [u8; 256] {
    let altgr = state[usize::from(VK_RMENU.0)] & 0x80 != 0;
    let held = ChordModifiers {
        control: held.control && !altgr,
        alt: held.alt && !altgr,
        ..held
    };
    for key in held.keys() {
        state[usize::from(key.0)] = 0;
    }
    state
}

fn is_modifier(virtual_key: VIRTUAL_KEY) -> bool {
    matches!(
        virtual_key,
        VK_CONTROL
            | VK_LCONTROL
            | VK_RCONTROL
            | VK_SHIFT
            | VK_LSHIFT
            | VK_RSHIFT
            | VK_MENU
            | VK_LMENU
            | VK_RMENU
            | VK_LWIN
            | VK_RWIN
    )
}

// #############
// # The chord #
// #############

/// The hotkey fired with these `WM_HOTKEY` modifier flags.
pub(super) fn note_hotkey_chord(flags: u32) {
    HELD.with(|held| held.set(ChordModifiers::from_hotkey(flags)));
}

/// A run made by `chord` may open Start, its modifiers perhaps still held:
/// those down now are the hotkey's.
pub fn note_held_chord(chord: HotkeyChord) {
    // SAFETY: reads the system's key state; no pointers.
    let held = ChordModifiers::from_chord(chord).still_down(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0);
    HELD.with(|cell| cell.set(held));
}

/// Start hid, lost activation, or opened some other way: no key it sees from
/// here on comes from the hotkey press.
pub fn forget_hotkey_chord() {
    HELD.with(|held| held.set(ChordModifiers::NONE));
}

/// Read a keyboard message for Start before `TranslateMessage`: a modifier
/// coming up leaves the chord, and a key going down while a chord modifier is
/// still held is translated here, in place of `TranslateMessage`, with that
/// modifier up. It yields the characters to deliver for the keystroke: none
/// for a dead key, whose accent waits in the keyboard's state for the next
/// key as it would after `TranslateMessage`. A key that stays a command, or
/// translates to nothing, yields `None` and goes on as usual.
pub(super) fn plain_typing(message: u32, virtual_key: u16, lparam: isize) -> Option<Vec<char>> {
    let virtual_key = VIRTUAL_KEY(virtual_key);
    let held = HELD.with(Cell::get);
    if !held.any() {
        return None;
    }
    match message {
        WM_KEYUP | WM_SYSKEYUP => {
            HELD.with(|cell| cell.set(held.without_released(virtual_key)));
            None
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            // SAFETY: reads this thread's key state as of the message being
            // processed; it touches no memory we own.
            let held = held.still_down(|key| unsafe { GetKeyState(i32::from(key.0)) } < 0);
            HELD.with(|cell| cell.set(held));
            if !held.any() || is_modifier(virtual_key) {
                return None;
            }
            let mut state = [0u8; 256];
            // SAFETY: fills the 256-byte array it is given.
            unsafe { GetKeyboardState(&mut state) }.ok()?;
            let state = with_chord_up(state, held);
            let down = |key: VIRTUAL_KEY| state[usize::from(key.0)] & 0x80 != 0;
            let modifiers = KeyModifiers {
                shift: down(VK_SHIFT),
                control: down(VK_CONTROL),
                alt: down(VK_MENU),
            };
            if command_key(virtual_key.0, modifiers).is_some() {
                return None;
            }
            let scan_code = ((lparam >> 16) & 0xFF) as u32;
            let mut buffer = [0u16; 8];
            // SAFETY: the state and buffer are valid for the call's duration.
            // No flags: like `TranslateMessage`, it stores a dead key's accent
            // and combines a pending one.
            let written = unsafe {
                ToUnicode(
                    u32::from(virtual_key.0),
                    scan_code,
                    Some(&state),
                    &mut buffer,
                    0,
                )
            };
            match written {
                0 => None,
                written if written < 0 => Some(Vec::new()),
                written => Some(
                    char::decode_utf16(buffer[..written as usize].iter().copied())
                        .filter_map(Result::ok)
                        .filter(|character| !character.is_control())
                        .collect(),
                ),
            }
        }
        _ => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ChordModifiers, HELD, forget_hotkey_chord, is_modifier, note_hotkey_chord, plain_typing,
        with_chord_up,
    };
    use crate::config::{HotkeyChord, HotkeyKey};
    use crate::platform::input::KeyModifiers;
    use crate::platform::input::key_decode::command_key;
    use std::cell::Cell;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_CONTROL, MOD_SHIFT, VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT,
        VK_MENU, VK_RCONTROL, VK_RMENU, VK_SHIFT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{WM_KEYDOWN, WM_KEYUP};

    #[test]
    fn a_forgotten_chord_strips_nothing_from_any_later_key() {
        // The hotkey fired, then Start hid or opened another way.
        note_hotkey_chord(MOD_CONTROL.0 | MOD_SHIFT.0);
        assert!(HELD.with(Cell::get).any());
        forget_hotkey_chord();
        assert_eq!(HELD.with(Cell::get), ChordModifiers::NONE);
        assert_eq!(plain_typing(WM_KEYDOWN, 0x4E, 0), None);
        // A modifier coming up leaves the chord without typing anything.
        note_hotkey_chord(MOD_CONTROL.0);
        assert_eq!(plain_typing(WM_KEYUP, VK_CONTROL.0, 0), None);
        assert_eq!(HELD.with(Cell::get), ChordModifiers::NONE);
    }

    #[test]
    fn a_ring_s_shortcut_leaves_only_the_modifiers_still_down_on_it() {
        let chord = HotkeyChord { control: true, alt: true, shift: false, key: HotkeyKey::Space };
        let held = ChordModifiers::from_chord(chord);
        assert_eq!(held.still_down(|key| key == VK_MENU).keys(), [VK_MENU, VK_LMENU, VK_RMENU]);
        assert!(!held.still_down(|key| key == VK_SHIFT).any(), "not one of its own");
        assert!(!held.still_down(|_| false).any(), "let go before the pick");
    }

    #[test]
    fn altgr_keeps_its_ctrl_and_alt_through_the_strip() {
        let down = 0x80;
        let mut state = [0u8; 256];
        // AltGr: Right Alt with the synthetic Left Ctrl, plus the chord's Shift.
        for key in [
            VK_CONTROL,
            VK_LCONTROL,
            VK_MENU,
            VK_RMENU,
            VK_SHIFT,
            VK_LSHIFT,
        ] {
            state[usize::from(key.0)] = down;
        }
        let chord = ChordModifiers::from_hotkey(MOD_CONTROL.0 | MOD_ALT.0 | MOD_SHIFT.0);
        let plain = with_chord_up(state, chord);
        for key in [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU] {
            assert_eq!(plain[usize::from(key.0)], down);
        }
        assert_eq!(plain[usize::from(VK_SHIFT.0)], 0);
        // Without Right Alt, the chord's Ctrl and Alt are stripped as usual.
        state[usize::from(VK_RMENU.0)] = 0;
        state[usize::from(VK_LMENU.0)] = down;
        let plain = with_chord_up(state, chord);
        for key in [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_LMENU] {
            assert_eq!(plain[usize::from(key.0)], 0);
        }
    }

    #[test]
    fn the_chord_holds_its_modifiers_until_each_comes_up() {
        let chord = ChordModifiers::from_hotkey(MOD_CONTROL.0 | MOD_SHIFT.0);
        assert!(chord.any());
        // Shift comes up first: Ctrl is still stripped, Shift no longer is.
        let after_shift = chord.without_released(VK_LSHIFT);
        assert_eq!(after_shift.keys(), [VK_CONTROL, VK_LCONTROL, VK_RCONTROL]);
        // Ctrl up too: nothing is stripped, so a later Ctrl+V is a command.
        assert!(!after_shift.without_released(VK_CONTROL).any());
        // A key that is not a modifier leaves the chord as it was.
        assert_eq!(chord.without_released(VIRTUAL_KEY(0x4E)), chord);
    }

    #[test]
    fn a_modifier_seen_up_at_a_later_key_leaves_the_chord_for_good() {
        let chord = ChordModifiers::from_hotkey(MOD_CONTROL.0 | MOD_SHIFT.0);
        let control_only = chord.still_down(|key| key == VK_CONTROL);
        assert!(control_only.any());
        assert_eq!(
            control_only.without_released(VK_CONTROL),
            ChordModifiers::NONE
        );
        // Shift pressed again later is not part of the chord any more.
        assert!(!control_only.still_down(|key| key == VK_SHIFT).any());
    }

    #[test]
    fn a_letter_typed_through_the_held_chord_is_text_not_a_command() {
        let down = 0x80;
        let mut state = [0u8; 256];
        for key in [VK_CONTROL, VK_LCONTROL, VK_SHIFT, VK_LSHIFT] {
            state[usize::from(key.0)] = down;
        }
        // Caps Lock toggled on, and N going down.
        state[0x14] = 0x01;
        state[0x4E] = down;
        let chord = ChordModifiers::from_hotkey(MOD_CONTROL.0 | MOD_SHIFT.0);
        let plain = with_chord_up(state, chord);
        for key in [VK_CONTROL, VK_LCONTROL, VK_SHIFT, VK_LSHIFT] {
            assert_eq!(plain[usize::from(key.0)], 0);
        }
        assert_eq!((plain[0x14], plain[0x4E]), (0x01, down));
        // With the chord up, Ctrl+N is no longer a command: N types its letter.
        let with_control = |control: bool| KeyModifiers {
            control,
            ..KeyModifiers::default()
        };
        assert!(command_key(0x4E, with_control(true)).is_some());
        let control = plain[usize::from(VK_CONTROL.0)] & down != 0;
        assert!(command_key(0x4E, with_control(control)).is_none());
        // Once Ctrl came up and went down again, it is a modifier as usual.
        let after_release = chord
            .without_released(VK_CONTROL)
            .without_released(VK_SHIFT);
        let pressed_again = with_chord_up(state, after_release);
        let control = pressed_again[usize::from(VK_CONTROL.0)] & down != 0;
        assert!(command_key(0x56, with_control(control)).is_some());
    }

    #[test]
    fn only_modifier_keys_count_as_modifiers() {
        assert!(is_modifier(VK_CONTROL));
        assert!(is_modifier(VK_MENU));
        assert!(is_modifier(VK_SHIFT));
        assert!(!is_modifier(VIRTUAL_KEY(0x41)));
        assert!(!is_modifier(VIRTUAL_KEY(0x20)));
    }
}
