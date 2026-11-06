//! The converter window's keys as the shortcut tables list them: the
//! `converter.*` entries, each with what it does here. The window's key
//! handling reads the entries to know which key presses are which command, and
//! its hint row and Swap's tip read them for the chips and their order, so
//! the list in Settings, the hints and the handlers cannot disagree.

// -- Crate Imports --
use crate::locale::Catalog;
use crate::shortcuts::{Combo, KeyRef, Mods, SURFACE_KEYS, Scope, ShortcutDef, Surface};
use crate::ui::copy::{KeyPart, combo_parts, layout_legend};
use crate::ui::start::{StartKey, StartModifiers};

/// What a key of the window does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum KeyCommand {
    /// Copy the result with its unit, or a row's code.
    Copy,
    /// Trade the two units.
    Swap,
    /// Move up or down the rail's pages.
    Category,
    /// Go to the rail's search box.
    Search,
    /// Close the window, once nothing inside it is open.
    Close,
}

/// What each converter entry of the tables does, by its id.
const COMMANDS: [(&str, KeyCommand); 5] = [
    ("converter.close", KeyCommand::Close),
    ("converter.copy", KeyCommand::Copy),
    ("converter.swap", KeyCommand::Swap),
    ("converter.category", KeyCommand::Category),
    ("converter.search", KeyCommand::Search),
];

/// One converter entry of the tables, and what it does.
#[derive(Clone, Copy, Debug)]
pub(super) struct ConverterKey {
    pub(super) def: &'static ShortcutDef,
    pub(super) command: KeyCommand,
}

/// The converter's entries in the tables' order.
pub(super) fn converter_keys() -> impl Iterator<Item = ConverterKey> {
    SURFACE_KEYS.iter().filter(|def| def.scope == Scope::Surface(Surface::Converter)).filter_map(|def| {
        COMMANDS.iter().find(|(id, _)| *id == def.id).map(|(_, command)| ConverterKey { def, command: *command })
    })
}

/// Whether `key` pressed with `modifiers` is `combo`. The keys that reach the
/// window as command keys are the ones named here; a letter with modifiers
/// reaches it as a chord (`chord_command`), Ctrl+F as the Find key.
fn is_pressed(combo: &Combo, key: StartKey, modifiers: StartModifiers) -> bool {
    let held = Mods { control: modifiers.control, alt: modifiers.alt, shift: modifiers.shift };
    combo.mods == held
        && match combo.key {
            KeyRef::Escape => key == StartKey::Escape,
            KeyRef::Enter => key == StartKey::Enter,
            KeyRef::UpDown => matches!(key, StartKey::Up | StartKey::Down),
            KeyRef::Letter(b'F') => key == StartKey::Find,
            _ => false,
        }
}

/// What `key` pressed with `modifiers` asks of the window, if anything.
pub(in crate::ui) fn key_command(key: StartKey, modifiers: StartModifiers) -> Option<KeyCommand> {
    let answers = |entry: &ConverterKey| entry.def.keys.iter().any(|combo| is_pressed(combo, key, modifiers));
    converter_keys().find(answers).map(|entry| entry.command)
}

/// What the chord of upper-case `letter` with these modifiers asks, if
/// anything.
pub(in crate::ui) fn chord_command(letter: u8, control: bool, alt: bool, shift: bool) -> Option<KeyCommand> {
    let held = Mods { control, alt, shift };
    let answers = |entry: &ConverterKey| entry.def.keys.iter().any(|combo| combo.mods == held && combo.key == KeyRef::Letter(letter));
    converter_keys().find(answers).map(|entry| entry.command)
}

/// The chips of an entry's first keys, in `catalog`'s key names: one for
/// each key, the arrows one chip.
pub(super) fn key_parts(entry: &ConverterKey, catalog: &Catalog) -> Vec<KeyPart> {
    entry.def.keys.first().map_or_else(Vec::new, |combo| combo_parts(combo, catalog, &layout_legend))
}

/// The chips of the keys `command` answers, for a tip.
pub(super) fn command_parts(command: KeyCommand, catalog: &Catalog) -> Vec<KeyPart> {
    converter_keys().find(|entry| entry.command == command).map_or_else(Vec::new, |entry| key_parts(&entry, catalog))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{COMMANDS, KeyCommand, chord_command, converter_keys, key_command, key_parts};
    use crate::locale::Catalog;
    use crate::shortcuts::{Scope, SURFACE_KEYS, Surface};
    use crate::ui::start::{StartKey, StartModifiers};

    #[test]
    fn every_converter_entry_of_the_tables_does_one_thing_and_every_command_has_its_entry() {
        let listed: Vec<&str> = SURFACE_KEYS.iter().filter(|def| def.scope == Scope::Surface(Surface::Converter)).map(|def| def.id).collect();
        assert_eq!(listed, COMMANDS.map(|(id, _)| id), "the tables' order, Esc first");
        let found: Vec<KeyCommand> = converter_keys().map(|entry| entry.command).collect();
        assert_eq!(found, COMMANDS.map(|(_, command)| command), "no entry without a command");
        for (index, (_, command)) in COMMANDS.iter().enumerate() {
            assert!(COMMANDS[index + 1..].iter().all(|(_, other)| other != command), "{command:?} twice");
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
            converter_keys()
                .map(|entry| key_parts(&entry, catalog).into_iter().map(|part| part.text).collect::<Vec<_>>().join("|"))
                .collect::<Vec<_>>()
        };
        assert_eq!(caps("en"), ["Esc", "Enter", "Ctrl|Shift|S", "Ctrl|Up Down", "Ctrl|F"]);
        assert_eq!(caps("fr"), ["\u{c9}chap", "Entr\u{e9}e", "Ctrl|Maj|S", "Ctrl|Haut Bas", "Ctrl|F"]);
    }
}
