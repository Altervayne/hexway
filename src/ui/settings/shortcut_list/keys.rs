//! Keys as the list compares, names and reads them: a chord from a setting,
//! from a fixed key of the tables or from what was typed or pressed, in one
//! form; the words a key goes by in English, French and the language shown;
//! and which fixed key answers which pressed one (the arrows are one fixed
//! key, and a person may press any of the four).

// -- Crate Imports --
use super::super::copy::{KEY_BACKSPACE, KEY_DOWN, KEY_UP};
use super::line::WinKey;
use crate::config::{HotkeyChord, HotkeyKey};
use crate::locale::{Catalog, folded_text};
use crate::shortcuts::{Combo, KeyRef};
use crate::ui::copy::{KEY_ALT, KEY_CTRL, KEY_SHIFT, KEY_WIN, key_text, layout_legend};

/// The key of a chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Key {
    Letter(u8),
    Digit(u8),
    /// A top-row key found by its place, 1 to 9: the digit a person types
    /// for it, whatever the layout prints on it.
    Place(u8),
    Function(u8),
    Space,
    Escape,
    Enter,
    Tab,
    /// The four arrow keys together.
    Arrows,
    /// The up and down arrows together.
    UpDown,
    Up,
    Down,
    Left,
    Right,
    Plus,
    Minus,
    Backspace,
    PrintScreen,
    PageUp,
    PageDown,
    Home,
    End,
    /// The digits 1 to 9 together.
    OneToNine,
}

/// A key with the modifiers held; `key` is `None` for modifiers alone, as a
/// query may name them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct Chord {
    pub(in crate::ui) control: bool,
    pub(in crate::ui) alt: bool,
    pub(in crate::ui) shift: bool,
    pub(in crate::ui) windows: bool,
    pub(in crate::ui) key: Option<Key>,
}

impl Chord {
    pub(in crate::ui) fn of_hotkey(chord: HotkeyChord) -> Chord {
        let key = match chord.key {
            HotkeyKey::Letter(code) => Key::Letter(code),
            HotkeyKey::Digit(code) => Key::Digit(code),
            HotkeyKey::Function(number) => Key::Function(number),
            HotkeyKey::Space => Key::Space,
        };
        Chord { control: chord.control, alt: chord.alt, shift: chord.shift, windows: false, key: Some(key) }
    }

    /// A Windows key chord Hexway takes; the key alone has no other key.
    pub(in crate::ui) fn of_win(win: WinKey) -> Chord {
        let key = match win {
            WinKey::Tap => None,
            WinKey::Number => Some(Key::OneToNine),
            WinKey::Tray => Some(Key::Letter(b'B')),
            WinKey::Taskbar => Some(Key::Letter(b'T')),
            WinKey::QuickLink => Some(Key::Letter(b'X')),
            WinKey::ClipboardHistory => Some(Key::Letter(b'V')),
        };
        Chord { control: false, alt: false, shift: false, windows: true, key }
    }

    /// A fixed key's chord; Ctrl held alone is the modifier with no key.
    pub(in crate::ui) fn of_combo(combo: &Combo) -> Chord {
        let Combo { mods, .. } = *combo;
        let key = match combo.key {
            KeyRef::Control => return Chord { control: true, alt: mods.alt, shift: mods.shift, windows: false, key: None },
            KeyRef::PageUp => Key::PageUp,
            KeyRef::PageDown => Key::PageDown,
            KeyRef::Home => Key::Home,
            KeyRef::End => Key::End,
            KeyRef::Escape => Key::Escape,
            KeyRef::Enter => Key::Enter,
            KeyRef::Tab => Key::Tab,
            KeyRef::Space => Key::Space,
            KeyRef::Arrows => Key::Arrows,
            KeyRef::UpDown => Key::UpDown,
            KeyRef::Left => Key::Left,
            KeyRef::Right => Key::Right,
            KeyRef::Plus => Key::Plus,
            KeyRef::Minus => Key::Minus,
            KeyRef::Letter(code) => Key::Letter(code),
            KeyRef::Digit(place) if combo.by_place => Key::Place(place),
            KeyRef::Digit(code) => Key::Digit(code),
            KeyRef::Function(number) => Key::Function(number),
            KeyRef::PrintScreen => Key::PrintScreen,
        };
        Chord { control: mods.control, alt: mods.alt, shift: mods.shift, windows: false, key: Some(key) }
    }

    /// Whether this chord, a shortcut's, answers the `typed` one: the same
    /// modifiers and a key it takes; or, when `typed` names modifiers alone,
    /// at least those.
    pub(in crate::ui) fn answers(&self, typed: &Chord) -> bool {
        let Some(wanted) = typed.key else {
            return (!typed.control || self.control)
                && (!typed.alt || self.alt)
                && (!typed.shift || self.shift)
                && (!typed.windows || self.windows);
        };
        (self.control, self.alt, self.shift, self.windows) == (typed.control, typed.alt, typed.shift, typed.windows)
            && self.key.is_some_and(|key| key.takes(wanted))
    }
}

impl Key {
    /// Whether a shortcut on this key takes a press of `pressed`.
    fn takes(self, pressed: Key) -> bool {
        match self {
            Key::Arrows => matches!(pressed, Key::Arrows | Key::Up | Key::Down | Key::Left | Key::Right),
            Key::UpDown => matches!(pressed, Key::UpDown | Key::Up | Key::Down),
            Key::OneToNine => matches!(pressed, Key::OneToNine | Key::Digit(b'1'..=b'9') | Key::Place(1..=9)),
            Key::Place(place) => pressed == Key::Place(place) || pressed == Key::Digit(b'0' + place),
            other => other == pressed,
        }
    }

    /// The keys a person can name that have a word in the catalog.
    const NAMED: [Key; 16] = [
        Key::PageUp,
        Key::PageDown,
        Key::Home,
        Key::End,
        Key::Space,
        Key::Escape,
        Key::Enter,
        Key::Tab,
        Key::Arrows,
        Key::UpDown,
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::Backspace,
        Key::PrintScreen,
    ];

    /// The key's name in `catalog`; the keys the tables name are worded by
    /// `key_text`, the one place that does.
    fn name(self, catalog: &Catalog) -> Option<String> {
        let word = |key| Some(catalog.text(key).to_owned());
        let table = |key, by_place| Some(key_text(key, by_place, catalog, &layout_legend));
        match self {
            Key::Letter(code) => table(KeyRef::Letter(code), false),
            Key::Digit(code) => table(KeyRef::Digit(code), false),
            Key::Place(place) => table(KeyRef::Digit(place), true),
            Key::Function(number) => table(KeyRef::Function(number), false),
            Key::Space => table(KeyRef::Space, false),
            Key::Escape => table(KeyRef::Escape, false),
            Key::Enter => table(KeyRef::Enter, false),
            Key::Tab => table(KeyRef::Tab, false),
            Key::Arrows => table(KeyRef::Arrows, false),
            Key::UpDown => table(KeyRef::UpDown, false),
            Key::Left => table(KeyRef::Left, false),
            Key::Right => table(KeyRef::Right, false),
            Key::Plus => table(KeyRef::Plus, false),
            Key::Minus => table(KeyRef::Minus, false),
            Key::PrintScreen => table(KeyRef::PrintScreen, false),
            Key::PageUp => table(KeyRef::PageUp, false),
            Key::PageDown => table(KeyRef::PageDown, false),
            Key::Home => table(KeyRef::Home, false),
            Key::End => table(KeyRef::End, false),
            Key::OneToNine => Some("1-9".to_owned()),
            Key::Up => word(KEY_UP),
            Key::Down => word(KEY_DOWN),
            Key::Backspace => word(KEY_BACKSPACE),
        }
    }
}

/// The words of a chord, modifiers first, in `catalog`.
pub(in crate::ui) fn chord_words(chord: &Chord, catalog: &Catalog) -> Vec<String> {
    let mut words: Vec<String> = [
        (chord.control, KEY_CTRL),
        (chord.alt, KEY_ALT),
        (chord.shift, KEY_SHIFT),
        (chord.windows, KEY_WIN),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .map(|(_, key)| catalog.text(key).to_owned())
    .collect();
    words.extend(chord.key.and_then(|key| key.name(catalog)));
    words
}

/// A chord written out for a sentence: "Ctrl+Shift+M".
pub(in crate::ui) fn chord_text(chord: &Chord, catalog: &Catalog) -> String {
    chord_words(chord, catalog).join("+")
}

/// The catalogs a key may be named in: the one shown, English and French.
pub(super) fn catalogs(shown: &Catalog) -> [&Catalog; 3] {
    [shown, Catalog::english(), Catalog::bundled("fr").unwrap_or_else(Catalog::english)]
}

/// Every word a chord goes by in the language shown, English and French,
/// folded, for search to find it by.
pub(in crate::ui) fn chord_search_words(chord: &Chord, shown: &Catalog) -> String {
    let words: Vec<String> = catalogs(shown).iter().flat_map(|catalog| chord_words(chord, catalog)).collect();
    folded_text(&words.join(" "))
}

/// The modifiers' words besides the catalogs': "control" and "windows".
const MODIFIER_ALIASES: [(&str, usize); 2] = [("control", 0), ("windows", 3)];
/// The words for keys a catalog names with a phrase or not at all.
const KEY_ALIASES: [(&str, Key); 13] = [
    ("escape", Key::Escape),
    ("return", Key::Enter),
    ("up", Key::Up),
    ("haut", Key::Up),
    ("down", Key::Down),
    ("bas", Key::Down),
    ("arrow", Key::Arrows),
    ("fleche", Key::Arrows),
    ("plus", Key::Plus),
    ("minus", Key::Minus),
    ("moins", Key::Minus),
    ("-", Key::Minus),
    ("=", Key::Plus),
];

/// A typed query read as a chord ("ctrl alt m", "Ctrl + Alt + M", "maj
/// echap"), or `None` when some word of it is not a key or a modifier, or it
/// names two keys.
pub(in crate::ui) fn parse_chord(query: &str, shown: &Catalog) -> Option<Chord> {
    let folded = folded_text(&query.replace('+', " "));
    let mut chord = Chord { control: false, alt: false, shift: false, windows: false, key: None };
    let mut any = false;
    for word in folded.split_whitespace() {
        any = true;
        if let Some(index) = modifier_of(word, shown) {
            match index {
                0 => chord.control = true,
                1 => chord.alt = true,
                2 => chord.shift = true,
                _ => chord.windows = true,
            }
        } else if chord.key.is_none() {
            chord.key = Some(key_of(word, shown)?);
        } else {
            return None;
        }
    }
    any.then_some(chord)
}

/// Which modifier `word` names: 0 Ctrl, 1 Alt, 2 Shift, 3 Win.
fn modifier_of(word: &str, shown: &Catalog) -> Option<usize> {
    if let Some((_, index)) = MODIFIER_ALIASES.iter().find(|(alias, _)| *alias == word) {
        return Some(*index);
    }
    let names = [KEY_CTRL, KEY_ALT, KEY_SHIFT, KEY_WIN];
    catalogs(shown)
        .iter()
        .find_map(|catalog| names.iter().position(|name| folded_text(catalog.text(*name)) == word))
}

/// The key `word` names.
fn key_of(word: &str, shown: &Catalog) -> Option<Key> {
    let mut characters = word.chars();
    if let (Some(first), None) = (characters.next(), characters.next()) {
        if first.is_ascii_lowercase() {
            return Some(Key::Letter(first.to_ascii_uppercase() as u8));
        }
        if first.is_ascii_digit() {
            return Some(Key::Digit(first as u8));
        }
    }
    if let Some(number) = word.strip_prefix('f').and_then(|digits| digits.parse::<u8>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some(Key::Function(number));
    }
    if let Some((_, key)) = KEY_ALIASES.iter().find(|(alias, _)| *alias == word) {
        return Some(*key);
    }
    catalogs(shown).iter().find_map(|catalog| {
        Key::NAMED.into_iter().find(|key| key.name(catalog).is_some_and(|name| folded_text(&name) == word))
    })
}
