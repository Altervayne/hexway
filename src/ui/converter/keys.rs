//! The converter window's keys, in one table: what each does, the keys it
//! answers, and the word its hint shows after its keycap. The window's key
//! handling and its hint row both read the table, in its order.

// -- Crate Imports --
use crate::config::{HotkeyChord, HotkeyKey};
use crate::locale::{Catalog, TextKey};
use crate::ui::copy::{KEY_CTRL, KEY_ENTER, KEY_ESCAPE, KEY_UP_DOWN, chord_keys};
use crate::ui::start::{StartKey, StartModifiers};

const HINT_COPY: TextKey = TextKey::new("converter.hint_copy");
const HINT_SWAP: TextKey = TextKey::new("converter.hint_swap");
const HINT_CATEGORY: TextKey = TextKey::new("converter.hint_category");
const HINT_CLOSE: TextKey = TextKey::new("converter.hint_close");
/// Between a chord's keys on its keycap.
const KEY_JOIN: &str = "+";

/// What a key of the window does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum KeyCommand {
    /// Copy the result with its unit.
    Copy,
    /// Trade the two units.
    Swap,
    /// Move up or down the rail's kinds.
    Category,
    /// Go to the rail's search box.
    Search,
    /// Close the window, once nothing inside it is open.
    Close,
}

/// How a key is named on its keycap after Ctrl.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Name {
    Word(TextKey),
    Letter(char),
}

/// The keys an entry answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Keys {
    /// A command key pressed alone, and its name on the keycap.
    Alone(StartKey, TextKey),
    /// A letter with modifiers, which reaches the window as a chord.
    Chord(HotkeyChord),
    /// Any of these command keys with Control held, and its name after
    /// Ctrl on the keycap.
    Control(&'static [StartKey], Name),
}

/// One key of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ConverterKey {
    /// The id the shortcut registry lists the key under.
    pub(super) id: &'static str,
    pub(super) command: KeyCommand,
    pub(super) keys: Keys,
    /// The word after its keycap in the hint row; `None` keeps it out.
    pub(super) hint: Option<TextKey>,
}

/// Every key of the window, in the order the hint row shows them.
pub(super) const KEYS: [ConverterKey; 5] = [
    ConverterKey {
        id: "converter.copy",
        command: KeyCommand::Copy,
        keys: Keys::Alone(StartKey::Enter, KEY_ENTER),
        hint: Some(HINT_COPY),
    },
    ConverterKey {
        id: "converter.swap",
        command: KeyCommand::Swap,
        keys: Keys::Chord(HotkeyChord { control: true, alt: false, shift: true, key: HotkeyKey::Letter(b'S') }),
        hint: Some(HINT_SWAP),
    },
    ConverterKey {
        id: "converter.category",
        command: KeyCommand::Category,
        keys: Keys::Control(&[StartKey::Up, StartKey::Down], Name::Word(KEY_UP_DOWN)),
        hint: Some(HINT_CATEGORY),
    },
    ConverterKey {
        id: "converter.search",
        command: KeyCommand::Search,
        keys: Keys::Control(&[StartKey::Find], Name::Letter('F')),
        hint: None,
    },
    ConverterKey {
        id: "converter.close",
        command: KeyCommand::Close,
        keys: Keys::Alone(StartKey::Escape, KEY_ESCAPE),
        hint: Some(HINT_CLOSE),
    },
];

/// What `key` pressed with `modifiers` asks of the window, if anything.
pub(in crate::ui) fn key_command(key: StartKey, modifiers: StartModifiers) -> Option<KeyCommand> {
    let control = StartModifiers { control: true, ..StartModifiers::default() };
    let answers = |entry: &&ConverterKey| match entry.keys {
        Keys::Alone(alone, _) => alone == key && modifiers == StartModifiers::default(),
        Keys::Control(held, _) => held.contains(&key) && modifiers == control,
        Keys::Chord(_) => false,
    };
    KEYS.iter().find(answers).map(|entry| entry.command)
}

/// What the chord of upper-case `letter` with these modifiers asks, if
/// anything.
pub(in crate::ui) fn chord_command(letter: u8, control: bool, alt: bool, shift: bool) -> Option<KeyCommand> {
    let pressed = HotkeyChord { control, alt, shift, key: HotkeyKey::Letter(letter) };
    let answers = |entry: &&ConverterKey| entry.keys == Keys::Chord(pressed);
    KEYS.iter().find(answers).map(|entry| entry.command)
}

/// The text of an entry's keycap, in `catalog`'s key names.
pub(super) fn keycap_text(entry: &ConverterKey, catalog: &Catalog) -> String {
    match entry.keys {
        Keys::Alone(_, name) => catalog.text(name).to_owned(),
        Keys::Chord(chord) => chord_keys(chord, catalog).join(KEY_JOIN),
        Keys::Control(_, Name::Word(name)) => [catalog.text(KEY_CTRL), catalog.text(name)].join(KEY_JOIN),
        Keys::Control(_, Name::Letter(letter)) => format!("{}{KEY_JOIN}{letter}", catalog.text(KEY_CTRL)),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{KEYS, KeyCommand, chord_command, key_command, keycap_text};
    use crate::locale::Catalog;
    use crate::ui::start::{StartKey, StartModifiers};

    #[test]
    fn each_key_does_one_thing_under_its_own_id() {
        for (index, entry) in KEYS.iter().enumerate() {
            assert!(entry.id.starts_with("converter."), "{}", entry.id);
            assert!(KEYS[index + 1..].iter().all(|other| other.id != entry.id && other.command != entry.command), "{}", entry.id);
        }
    }

    #[test]
    fn enter_copies_escape_closes_and_control_shift_s_swaps() {
        let plain = StartModifiers::default();
        assert_eq!(key_command(StartKey::Enter, plain), Some(KeyCommand::Copy));
        assert_eq!(key_command(StartKey::Escape, plain), Some(KeyCommand::Close));
        let control = StartModifiers { control: true, ..plain };
        assert_eq!(key_command(StartKey::Enter, control), None, "Ctrl+Enter is not Enter");
        assert_eq!(key_command(StartKey::Tab, plain), None);
        assert_eq!(chord_command(b'S', true, false, true), Some(KeyCommand::Swap));
        assert_eq!(chord_command(b'S', true, false, false), None, "Ctrl+S alone");
        assert_eq!(chord_command(b'S', true, true, true), None, "with Alt");
    }

    #[test]
    fn control_up_and_down_change_the_kind_and_control_f_finds() {
        let plain = StartModifiers::default();
        let control = StartModifiers { control: true, ..plain };
        let shifted = StartModifiers { shift: true, ..control };
        assert_eq!(key_command(StartKey::Up, control), Some(KeyCommand::Category));
        assert_eq!(key_command(StartKey::Down, control), Some(KeyCommand::Category));
        assert_eq!(key_command(StartKey::Find, control), Some(KeyCommand::Search));
        for key in [StartKey::Up, StartKey::Down, StartKey::Find] {
            assert_eq!(key_command(key, plain), None, "{key:?} alone");
            assert_eq!(key_command(key, shifted), None, "{key:?} with Shift");
        }
    }

    #[test]
    fn the_keycaps_read_in_each_language() {
        let caps = |tag: &str| {
            let catalog = Catalog::bundled(tag).expect("bundled");
            KEYS.iter().map(|entry| keycap_text(entry, catalog)).collect::<Vec<_>>()
        };
        assert_eq!(caps("en"), ["Enter", "Ctrl+Shift+S", "Ctrl+Up Down", "Ctrl+F", "Esc"]);
        assert_eq!(caps("fr"), ["Entr\u{e9}e", "Ctrl+Maj+S", "Ctrl+Haut Bas", "Ctrl+F", "\u{c9}chap"]);
    }
}
