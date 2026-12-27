//! The words of About's Installation group: Hexway's version, and the row
//! that opens the uninstaller, with the reason it waits on a copy Setup did
//! not install.

// -- Crate Imports --
use super::row_copy::RowCopy;
use crate::locale::{TemplateKey, TextKey};

pub(super) const GROUP_INSTALLATION: TextKey = TextKey::new("settings.group.installation");

pub const VERSION: RowCopy = RowCopy {
    group: GROUP_INSTALLATION,
    label: Some(TextKey::new("settings.row.version.label")),
    help: None,
    keywords: TextKey::new("settings.row.version.keywords"),
    step: None,
    detail: None,
};
/// The version row's value: "Hexway 1.0.0".
pub const VERSION_VALUE: TemplateKey<1> = TemplateKey::new("settings.row.version.value", ["version"]);

pub const UNINSTALL: RowCopy = RowCopy {
    group: GROUP_INSTALLATION,
    label: Some(TextKey::new("settings.row.uninstall.label")),
    help: Some(TextKey::new("settings.row.uninstall.help")),
    keywords: TextKey::new("settings.row.uninstall.keywords"),
    step: None,
    detail: None,
};
pub const UNINSTALL_BUTTON: TextKey = TextKey::new("settings.button.uninstall");
/// Why the uninstall row waits: this copy is not the installed one.
pub const NOT_INSTALLED: TextKey = TextKey::new("settings.row.uninstall.not_installed");
