//! Keys as keycaps and sentences name them, and a chord written out from
//! them. A chord is kept as the chord and written out when drawn.

// -- Crate Imports --
use super::template::fill;
use crate::config::{HotkeyChord, HotkeyKey};

pub const KEY_CTRL: &str = "Ctrl";
pub const KEY_ALT: &str = "Alt";
pub const KEY_SHIFT: &str = "Shift";
pub const KEY_WIN: &str = "Win";
pub const KEY_SPACE: &str = "Space";
pub const KEY_FUNCTION: &str = "F{number}";
/// Between a chord's keys.
pub const KEY_JOIN: &str = "+";

/// A chord's last key.
pub fn key_name(key: HotkeyKey) -> String {
    match key {
        HotkeyKey::Letter(code) | HotkeyKey::Digit(code) => (code as char).to_string(),
        HotkeyKey::Function(number) => fill(KEY_FUNCTION, &[("number", &number.to_string())]),
        HotkeyKey::Space => KEY_SPACE.to_owned(),
    }
}

/// A chord's keys, modifiers first.
pub fn chord_keys(chord: HotkeyChord) -> Vec<String> {
    let mut keys: Vec<String> = [
        (chord.control, KEY_CTRL),
        (chord.alt, KEY_ALT),
        (chord.shift, KEY_SHIFT),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .map(|(_, name)| name.to_owned())
    .collect();
    keys.push(key_name(chord.key));
    keys
}

/// A chord written out: "Ctrl+Shift+Space".
pub fn chord_text(chord: HotkeyChord) -> String {
    chord_keys(chord).join(KEY_JOIN)
}
