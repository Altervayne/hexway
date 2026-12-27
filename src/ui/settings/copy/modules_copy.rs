//! The words of the Modules page's cards: the line that opens the page, what
//! each module is for, whether it is added, and how to add it.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use super::screen_tools_copy::PAGE_MODULES;
use crate::locale::{TemplateKey, TextKey};

pub const MODULES_LEAD: TextKey = TextKey::new("settings.row.module_cards.help");
/// The cards as search shows them.
pub const MODULE_CARDS: RowCopy = copy(
    PAGE_MODULES,
    TextKey::new("settings.row.module_cards.label"),
    MODULES_LEAD,
    TextKey::new("settings.row.module_cards.keywords"),
);
/// Atop the page while the install's record cannot be read.
pub const MODULES_UNREAD: TextKey = TextKey::new("settings.modules.unread");

/// Setup's Modules page says these too.
pub const WHAT_HEXPICK: TextKey = TextKey::new("installer.tools.hexpick");
pub const WHAT_HEXSNAP: TextKey = TextKey::new("installer.tools.hexsnap");
pub const WHAT_HEXSPAN: TextKey = TextKey::new("installer.tools.hexspan");
pub const WHAT_HEXBOARD: TextKey = TextKey::new("settings.modules.hexboard");

pub const MODULE_ADDED: TextKey = TextKey::new("settings.modules.added");
pub const MODULE_SETTINGS: TextKey = TextKey::new("settings.modules.settings");
pub const MODULE_HOW: TextKey = TextKey::new("settings.modules.how");
/// `{module}`: the module's name.
pub const MODULE_STEPS: TemplateKey<1> = TemplateKey::new("settings.modules.steps", ["module"]);
