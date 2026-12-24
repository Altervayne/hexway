//! A key press no app reads, sent while a hotkey's modifiers are still down.
//! Windows does not count a key a hotkey took: Ctrl+Shift or Alt+Shift let go
//! after one reads as pressed alone and switches the keyboard layout, and a
//! lone Alt focuses the app's menu bar. It is not the takeover's F24, which a
//! hotkey may hold (the takeover's own Ctrl+Alt+F24, or one the person chose)
//! and would be taken the same way.

// -- Windows Imports --
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL,
    VK_MENU, VK_SHIFT,
};

// -- Crate Imports --
use super::input::OWN_INPUT_MARK;
use crate::config::HotkeyChord;

/// A virtual key Windows leaves unassigned: no keyboard has it, no app reads
/// it, and no hotkey of Hexway can name it.
pub(super) const MASKING_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// Whether these modifiers, let go with no other key counted, do something of
/// their own.
pub(super) fn acts_alone(control: bool, alt: bool, shift: bool) -> bool {
    alt || control && shift
}

/// Mask `chord`'s modifiers, whose hotkey was just taken, while one of them
/// is still down.
pub fn mask_hotkey_modifiers(chord: HotkeyChord) {
    // SAFETY: reads the system's key state; no pointers.
    if needs_mask(chord, |key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0) {
        send_masking_key();
    }
}

fn needs_mask(chord: HotkeyChord, is_down: impl Fn(VIRTUAL_KEY) -> bool) -> bool {
    acts_alone(chord.control, chord.alt, chord.shift)
        && [(chord.control, VK_CONTROL), (chord.alt, VK_MENU), (chord.shift, VK_SHIFT)]
            .into_iter()
            .any(|(taken, key)| taken && is_down(key))
}

/// Press and release the masking key, marked as Hexway's own. Both events go
/// in one call, so nothing the person does lands between them.
pub(super) fn send_masking_key() {
    let inputs = masking_events();
    // SAFETY: two whole events; the call copies them.
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

fn masking_events() -> [INPUT; 2] {
    [Default::default(), KEYEVENTF_KEYUP].map(|flags| {
        let ki = KEYBDINPUT { wVk: MASKING_KEY, dwFlags: flags, dwExtraInfo: OWN_INPUT_MARK, ..Default::default() };
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{masking_events, needs_mask};
    use crate::config::{HotkeyChord, HotkeyKey};
    use crate::platform::input::OWN_INPUT_MARK;
    use windows::Win32::UI::Input::KeyboardAndMouse::{KEYEVENTF_KEYUP, VK_CONTROL, VK_SHIFT};

    fn chord(control: bool, alt: bool, shift: bool) -> HotkeyChord {
        HotkeyChord { control, alt, shift, key: HotkeyKey::Function(9) }
    }

    #[test]
    fn a_chord_whose_modifiers_act_alone_is_masked_and_no_other() {
        for (control, alt, shift, masked) in [
            (true, false, true, true),
            (false, true, true, true),
            (true, true, false, true),
            (true, true, true, true),
            (false, true, false, true),
            (true, false, false, false),
            (false, false, true, false),
            (false, false, false, false),
        ] {
            assert_eq!(needs_mask(chord(control, alt, shift), |_| true), masked, "{control} {alt} {shift}");
        }
    }

    #[test]
    fn with_all_the_modifiers_up_already_nothing_is_sent() {
        let both = chord(true, false, true);
        assert!(!needs_mask(both, |_| false));
        assert!(needs_mask(both, |key| key == VK_SHIFT) && needs_mask(both, |key| key == VK_CONTROL));
        assert!(!needs_mask(chord(false, true, false), |key| key == VK_SHIFT), "another modifier is not the chord's");
    }

    #[test]
    fn the_masking_key_goes_down_then_up_marked_as_hexway_s_own() {
        // SAFETY: both events were made as keyboard events.
        let keys = masking_events().map(|event| unsafe { event.Anonymous.ki });
        assert!(keys.iter().all(|key| key.wVk.0 == 0xE8 && key.dwExtraInfo == OWN_INPUT_MARK));
        assert_eq!(keys.map(|key| key.dwFlags), [Default::default(), KEYEVENTF_KEYUP]);
    }
}
