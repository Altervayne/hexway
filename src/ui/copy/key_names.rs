//! Keys as keycaps and sentences name them, and a chord written out from
//! them, in the active language: French says "Maj" and "Espace". A chord is
//! kept as the chord and written out when drawn; the names never reach a
//! file, which stores chords in English.

// -- Crate Imports --
use crate::config::{HotkeyChord, HotkeyKey};
use crate::locale::{Catalog, TemplateKey, TextKey};

pub const KEY_CTRL: TextKey = TextKey::new("key.ctrl");
pub const KEY_ALT: TextKey = TextKey::new("key.alt");
pub const KEY_SHIFT: TextKey = TextKey::new("key.shift");
pub const KEY_WIN: TextKey = TextKey::new("key.win");
pub const KEY_SPACE: TextKey = TextKey::new("key.space");
pub const KEY_ESCAPE: TextKey = TextKey::new("key.escape");
pub const KEY_ENTER: TextKey = TextKey::new("key.enter");
pub const KEY_UP_DOWN: TextKey = TextKey::new("key.up_down");
#[expect(dead_code, reason = "nothing shows Hexsnap's Print Screen switch yet")]
pub const KEY_PRINT_SCREEN: TextKey = TextKey::new("key.print_screen");
const KEY_FUNCTION: TemplateKey<1> = TemplateKey::new("key.function", ["number"]);
/// Between a chord's keys.
const KEY_JOIN: &str = "+";

/// A chord's last key.
pub fn key_name(key: HotkeyKey, catalog: &Catalog) -> String {
    match key {
        HotkeyKey::Letter(code) | HotkeyKey::Digit(code) => (code as char).to_string(),
        HotkeyKey::Function(number) => catalog.fill(KEY_FUNCTION, [&number.to_string()]),
        HotkeyKey::Space => catalog.text(KEY_SPACE).to_owned(),
    }
}

/// A chord's keys, modifiers first.
pub fn chord_keys(chord: HotkeyChord, catalog: &Catalog) -> Vec<String> {
    let mut keys: Vec<String> = [
        (chord.control, KEY_CTRL),
        (chord.alt, KEY_ALT),
        (chord.shift, KEY_SHIFT),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .map(|(_, name)| catalog.text(name).to_owned())
    .collect();
    keys.push(key_name(chord.key, catalog));
    keys
}

/// A chord written out: "Ctrl+Shift+Space".
pub fn chord_text(chord: HotkeyChord, catalog: &Catalog) -> String {
    chord_keys(chord, catalog).join(KEY_JOIN)
}
