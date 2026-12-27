//! What is said where a module that is not added was asked for. A module's
//! name is the same in every language.

// -- Crate Imports --
use super::Phrase;
use crate::config::{HotkeyChord, Module};
use crate::locale::{TemplateKey, TextKey};

/// {module}: the module's name.
const MODULE_NOT_ADDED: TemplateKey<1> = TemplateKey::new("modules.not_added", ["module"]);
/// The same as a reason among other words, with no full stop.
const MODULE_NOT_ADDED_REASON: TemplateKey<1> = TemplateKey::new("modules.not_added_reason", ["module"]);
/// The history, with no module whose captures it keeps.
pub const HISTORY_NEEDS_A_MODULE: TextKey = TextKey::new("modules.history_needs");

/// What is refused while Setup is about to take Hexway's place.
pub const WHILE_UPDATING: TextKey = TextKey::new("modules.while_updating");

/// The same where there is room for two words, a tip naming the module.
pub const NOT_ADDED_SHORT: TextKey = TextKey::new("modules.not_added_short");
/// The way to a module's card on Settings' Modules page.
pub const SHOW_ITS_CARD: TextKey = TextKey::new("modules.show_card");
/// {module}: the module added; {chord}: the keys it took; {name}: the hive
/// or the routine they no longer work for.
const TOOK_SHORTCUT: TemplateKey<3> = TemplateKey::new("modules.took_shortcut", ["module", "chord", "name"]);
/// The same for more than one shortcut.
pub const TOOK_SHORTCUTS: TextKey = TextKey::new("modules.took_shortcuts");

/// "Hexpick is added and uses Ctrl+Alt+C, so it no longer works for Work."
pub fn took_shortcut(module: Module, chord: HotkeyChord, name: &str) -> Phrase {
    Phrase::new(TOOK_SHORTCUT).with("module", module.name()).with_chord("chord", chord).with("name", name)
}

/// "Hexpick is not added", for a tip, a ring's centre or a routine's line.
pub fn not_added_reason(module: Module) -> Phrase {
    Phrase::new(MODULE_NOT_ADDED_REASON).with("module", module.name())
}

/// "Hexpick is not added."
pub fn not_added(module: Module) -> Phrase {
    Phrase::new(MODULE_NOT_ADDED).with("module", module.name())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::not_added;
    use crate::config::Module;
    use crate::locale::Catalog;

    #[test]
    fn the_line_names_the_module() {
        assert_eq!(not_added(Module::Hexpick).render(Catalog::english()), "Hexpick is not added.");
        assert_eq!(not_added(Module::Hexboard).render(Catalog::english()), "Hexboard is not added.");
    }
}
