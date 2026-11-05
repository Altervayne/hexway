//! What the keyboard layout in use prints on a digit-row key: `&`, `e` with
//! an acute accent and `"` on the first three of an AZERTY keyboard. Asked
//! each time it is drawn, never kept, since the layout can change at any
//! moment.

// -- Windows Imports --
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, MAPVK_VSC_TO_VK, MapVirtualKeyExW, ToUnicodeEx};

/// The scan code of the top row's first key; the next eight follow it.
const FIRST_DIGIT_SCAN: u32 = 0x02;
/// ToUnicodeEx's flag to leave the keyboard's dead-key state as it is.
const KEEP_KEY_STATE: u32 = 4;

/// The character the layout prints on the digit-row key at `place` (1 to 9),
/// or `None` when it prints none a person can read: a dead key, a control.
pub fn digit_key_legend(place: u8) -> Option<char> {
    legend_of(place, layout_character)
}

/// The legend of the key at `place` through `character`, which answers what
/// the layout types for a scan code.
fn legend_of(place: u8, character: impl Fn(u32) -> Option<char>) -> Option<char> {
    if !(1..=9).contains(&place) {
        return None;
    }
    character(FIRST_DIGIT_SCAN + u32::from(place) - 1).filter(|letter| !letter.is_control() && !letter.is_whitespace())
}

/// What the current layout types, unshifted, for `scan_code`.
fn layout_character(scan_code: u32) -> Option<char> {
    // SAFETY: reads the calling thread's layout handle.
    let layout = unsafe { GetKeyboardLayout(0) };
    // SAFETY: a plain lookup in that layout.
    let virtual_key = unsafe { MapVirtualKeyExW(scan_code, MAPVK_VSC_TO_VK, Some(layout)) };
    if virtual_key == 0 {
        return None;
    }
    let state = [0u8; 256];
    let mut buffer = [0u16; 4];
    // SAFETY: the state and buffer are valid for the call; the flag keeps a
    // dead key's pending accent untouched.
    let written = unsafe { ToUnicodeEx(virtual_key, scan_code, &state, &mut buffer, KEEP_KEY_STATE, Some(layout)) };
    if written != 1 {
        return None;
    }
    char::decode_utf16(buffer[..1].iter().copied()).next()?.ok()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::legend_of;

    #[test]
    fn a_place_asks_the_scan_code_of_its_key_and_keeps_only_a_readable_character() {
        let azerty = |scan: u32| ['&', '\u{e9}', '"'].get(scan.checked_sub(2)? as usize).copied();
        assert_eq!(legend_of(1, azerty), Some('&'));
        assert_eq!(legend_of(2, azerty), Some('\u{e9}'));
        assert_eq!(legend_of(3, azerty), Some('"'));
        assert_eq!(legend_of(4, azerty), None, "this layout says nothing for the fourth");
        assert_eq!(legend_of(0, |_| Some('x')), None);
        assert_eq!(legend_of(10, |_| Some('x')), None);
        assert_eq!(legend_of(2, |_| Some('\u{1}')), None, "a control is not a legend");
        let asked = std::cell::Cell::new(0);
        legend_of(9, |scan| {
            asked.set(scan);
            None
        });
        assert_eq!(asked.get(), 0x0A, "the ninth key is scan code 0x0A");
    }
}
