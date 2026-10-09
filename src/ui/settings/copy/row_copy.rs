//! The words of one settings row: its group heading, its label, its help
//! line, the further words search finds it by (Windows' own among them), and
//! what the history calls the setting inside a step.

// -- Crate Imports --
use crate::locale::TextKey;

/// One row's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowCopy {
    pub group: TextKey,
    /// `None` for a row whose label is a name: a hive's hotkey.
    pub label: Option<TextKey>,
    pub help: Option<TextKey>,
    /// Space-separated words search also finds the row by.
    pub keywords: TextKey,
    /// The setting as a step names it, mid-sentence: "Thickness to 40".
    pub step: Option<TextKey>,
}

pub(super) const fn copy(
    group: TextKey,
    label: TextKey,
    help: TextKey,
    keywords: TextKey,
) -> RowCopy {
    RowCopy {
        group,
        label: Some(label),
        help: Some(help),
        keywords,
        step: None,
    }
}

impl RowCopy {
    pub(super) const fn with_step(self, step: TextKey) -> RowCopy {
        RowCopy {
            step: Some(step),
            ..self
        }
    }
}

// Group headings shared by several pages.
pub const GROUP_RESET: TextKey = TextKey::new("settings.group.reset");
pub const GROUP_HOTKEY: TextKey = TextKey::new("settings.group.hotkey");
pub const GROUP_DEFAULTS: TextKey = TextKey::new("settings.group.defaults");

/// The help line under every page reset.
pub const RESET_PAGE_HELP: TextKey = TextKey::new("settings.row.reset_page.help");
