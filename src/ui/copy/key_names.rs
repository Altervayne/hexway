//! Keys as keycaps and sentences name them, and a chord written out from
//! them, in the active language: French says "Maj" and "Espace". A chord is
//! kept as the chord and written out when drawn; the names never reach a
//! file, which stores chords in English. A fixed key of the tables comes as
//! the parts a chip draws, one per key, a mouse gesture among them.

// -- Std Imports --
use std::sync::OnceLock;

// -- Crate Imports --
use crate::config::{HotkeyChord, HotkeyKey};
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::shortcuts::{Combo, KeyRef, Pointer};

pub const KEY_CTRL: TextKey = TextKey::new("key.ctrl");
pub const KEY_ALT: TextKey = TextKey::new("key.alt");
pub const KEY_SHIFT: TextKey = TextKey::new("key.shift");
pub const KEY_WIN: TextKey = TextKey::new("key.win");
pub const KEY_SPACE: TextKey = TextKey::new("key.space");
pub const KEY_ESCAPE: TextKey = TextKey::new("key.escape");
pub const KEY_ENTER: TextKey = TextKey::new("key.enter");
pub const KEY_DELETE: TextKey = TextKey::new("key.delete");
pub const KEY_UP_DOWN: TextKey = TextKey::new("key.up_down");
const KEY_PRINT_SCREEN: TextKey = TextKey::new("key.print_screen");
const KEY_TAB: TextKey = TextKey::new("key.tab");
const KEY_ARROWS: TextKey = TextKey::new("key.arrows");
const KEY_LEFT: TextKey = TextKey::new("key.left");
const KEY_RIGHT: TextKey = TextKey::new("key.right");
const KEY_PAGE_UP: TextKey = TextKey::new("key.page_up");
const KEY_PAGE_DOWN: TextKey = TextKey::new("key.page_down");
const KEY_HOME: TextKey = TextKey::new("key.home");
const KEY_END: TextKey = TextKey::new("key.end");
const KEY_CLICK: TextKey = TextKey::new("key.click");
const KEY_DRAG: TextKey = TextKey::new("key.drag");
const KEY_WHEEL: TextKey = TextKey::new("key.wheel");
const KEY_WHEEL_UP: TextKey = TextKey::new("key.wheel_up");
const KEY_WHEEL_DOWN: TextKey = TextKey::new("key.wheel_down");
/// The word a key found by its place goes by when its layout cannot name it.
const KEY_TOP_ROW: TextKey = TextKey::new("key.top_row");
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

/// One key of a chord as a chip draws it: its words, and the mouse gesture
/// it stands for when it is not a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyPart {
    pub text: String,
    pub pointer: Option<Pointer>,
}

impl KeyPart {
    fn key(text: String) -> KeyPart {
        KeyPart { text, pointer: None }
    }
}

/// The parts of a fixed key's chord, modifiers first. A key found by its
/// place is named by `legend`, which says what the layout prints on the key
/// at that place of the top row; a layout that cannot say gets the word.
pub fn combo_parts(combo: &Combo, catalog: &Catalog, legend: &dyn Fn(u8) -> Option<char>) -> Vec<KeyPart> {
    let mods = combo.mods;
    let mut parts: Vec<KeyPart> = [(mods.control, KEY_CTRL), (mods.alt, KEY_ALT), (mods.shift, KEY_SHIFT)]
        .into_iter()
        .filter(|(held, _)| *held)
        .map(|(_, name)| KeyPart::key(catalog.text(name).to_owned()))
        .collect();
    parts.push(KeyPart::key(key_text(combo.key, combo.by_place, catalog, legend)));
    parts
}

/// The words of one key, the only place a table key is named: a key found by
/// its place is named by `legend`, else by the word for the top row.
pub fn key_text(key: KeyRef, by_place: bool, catalog: &Catalog, legend: &dyn Fn(u8) -> Option<char>) -> String {
    let word = |key: TextKey| catalog.text(key).to_owned();
    match key {
        KeyRef::Escape => word(KEY_ESCAPE),
        KeyRef::Enter => word(KEY_ENTER),
        KeyRef::Tab => word(KEY_TAB),
        KeyRef::Space => word(KEY_SPACE),
        KeyRef::Arrows => word(KEY_ARROWS),
        KeyRef::UpDown => word(KEY_UP_DOWN),
        KeyRef::Left => word(KEY_LEFT),
        KeyRef::Right => word(KEY_RIGHT),
        KeyRef::PrintScreen => word(KEY_PRINT_SCREEN),
        KeyRef::Control => word(KEY_CTRL),
        KeyRef::PageUp => word(KEY_PAGE_UP),
        KeyRef::PageDown => word(KEY_PAGE_DOWN),
        KeyRef::Home => word(KEY_HOME),
        KeyRef::End => word(KEY_END),
        KeyRef::Plus => "+".to_owned(),
        KeyRef::Minus => "-".to_owned(),
        KeyRef::Function(number) => catalog.fill(KEY_FUNCTION, [&number.to_string()]),
        KeyRef::Letter(code) => char::from(code).to_string(),
        KeyRef::Digit(place) if by_place => legend(place).map_or_else(|| word(KEY_TOP_ROW), String::from),
        KeyRef::Digit(number) if number < 10 => char::from(b'0' + number).to_string(),
        KeyRef::Digit(code) => char::from(code).to_string(),
    }
}

/// One of Windows' own shortcuts written out: the `held` keys, then `key`.
pub fn windows_shortcut(held: &[TextKey], key: KeyRef, catalog: &Catalog) -> String {
    let mut keys: Vec<String> = held.iter().map(|name| catalog.text(*name).to_owned()).collect();
    keys.push(key_text(key, false, catalog, &|_| None));
    keys.join(KEY_JOIN)
}

/// A panel's own chord written out: the words of `keys`, then `letter`.
pub fn key_line(keys: &[TextKey], letter: Option<char>, catalog: &Catalog) -> String {
    let mut keys: Vec<String> = keys.iter().map(|name| catalog.text(*name).to_owned()).collect();
    keys.extend(letter.map(String::from));
    keys.join(KEY_JOIN)
}

/// What the keyboard layout in use prints on the digit-row key at `place`,
/// asked at each draw from the function the application installed.
pub fn layout_legend(place: u8) -> Option<char> {
    LEGEND.get().and_then(|ask| ask(place))
}

/// Install the function that asks the layout; the first one stays.
pub fn install_legend(ask: fn(u8) -> Option<char>) {
    let _ = LEGEND.set(ask);
}

static LEGEND: OnceLock<fn(u8) -> Option<char>> = OnceLock::new();

/// The part for a mouse gesture, a chip drawn with the mouse's picture.
pub fn pointer_part(pointer: Pointer, catalog: &Catalog) -> KeyPart {
    let text = match pointer {
        Pointer::Click => catalog.text(KEY_CLICK),
        Pointer::Drag => catalog.text(KEY_DRAG),
        Pointer::Wheel => catalog.text(KEY_WHEEL),
    };
    KeyPart { text: text.to_owned(), pointer: Some(pointer) }
}

/// The chip of the wheel turned one way: `away` from the person, or toward.
pub fn wheel_part(away: bool, catalog: &Catalog) -> KeyPart {
    let text = catalog.text(if away { KEY_WHEEL_UP } else { KEY_WHEEL_DOWN });
    KeyPart { text: text.to_owned(), pointer: Some(Pointer::Wheel) }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{KeyPart, combo_parts, pointer_part};
    use crate::locale::Catalog;
    use crate::shortcuts::{Combo, KeyRef, Mods, Pointer};

    fn words(combo: &Combo, catalog: &Catalog, legend: &dyn Fn(u8) -> Option<char>) -> Vec<String> {
        combo_parts(combo, catalog, legend).into_iter().map(|part| part.text).collect()
    }

    fn azerty(place: u8) -> Option<char> {
        ['&', '\u{e9}', '"'].get(usize::from(place).checked_sub(1)?).copied()
    }

    #[test]
    fn a_combo_reads_modifiers_first_then_its_key_in_the_language_shown() {
        let english = Catalog::english();
        let french = Catalog::bundled("fr").expect("bundled");
        let none = |_| None;
        let shifted = Combo::with(Mods::SHIFT, KeyRef::Arrows);
        assert_eq!(words(&shifted, english, &none), ["Shift", "Arrows"]);
        assert_eq!(words(&shifted, french, &none), ["Maj", "Fl\u{e8}ches"]);
        assert_eq!(words(&Combo::with(Mods::CONTROL, KeyRef::Letter(b'C')), english, &none), ["Ctrl", "C"]);
        assert_eq!(words(&Combo::bare(KeyRef::Escape), french, &none), ["\u{c9}chap"]);
        assert_eq!(words(&Combo::bare(KeyRef::Function(5)), english, &none), ["F5"]);
    }

    #[test]
    fn a_key_by_place_shows_the_legend_its_layout_prints_or_the_word_when_it_cannot_say() {
        let english = Catalog::english();
        let second = Combo::by_place(KeyRef::Digit(2));
        assert_eq!(words(&second, english, &azerty), ["\u{e9}"]);
        assert_eq!(words(&second, english, &|place| Some(char::from(b'0' + place))), ["2"]);
        assert_eq!(words(&second, english, &|_| None), ["Top row"]);
        let french = Catalog::bundled("fr").expect("bundled");
        assert_eq!(words(&second, french, &|_| None), ["Rang\u{e9}e du haut"]);
    }

    #[test]
    fn a_gesture_is_a_part_that_names_its_mouse_picture() {
        let english = Catalog::english();
        let click = pointer_part(Pointer::Click, english);
        assert_eq!(click, KeyPart { text: "Click".to_owned(), pointer: Some(Pointer::Click) });
        assert_eq!(pointer_part(Pointer::Wheel, english).text, "Wheel");
        assert_eq!(pointer_part(Pointer::Drag, Catalog::bundled("fr").expect("bundled")).text, "Glisser");
    }
}
