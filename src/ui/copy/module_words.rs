//! What is said where a module that is not added was asked for. A module's
//! name is the same in every language.

// -- Crate Imports --
use super::Phrase;
use crate::config::Module;
use crate::locale::{TemplateKey, TextKey};

/// {module}: the module's name.
const MODULE_NOT_ADDED: TemplateKey<1> = TemplateKey::new("modules.not_added", ["module"]);
/// The history, with no module whose captures it keeps.
pub const HISTORY_NEEDS_A_MODULE: TextKey = TextKey::new("modules.history_needs");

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
