//! The words of one settings row: its group heading, its label, its help
//! line, the further words search finds it by (Windows' own among them), what
//! the history calls the setting inside a step, and the sheet its info button
//! opens.

// -- Crate Imports --
use super::sheet_copy::Sheet;
use crate::locale::TextKey;

/// One row's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowCopy {
    pub group: TextKey,
    /// `None` for a row whose label is a name (a hive's hotkey), or names a
    /// page.
    pub label: Option<TextKey>,
    /// `None` for a row with no help, or whose help names a page.
    pub help: Option<TextKey>,
    /// Space-separated words search also finds the row by.
    pub keywords: TextKey,
    /// The setting as a step names it, mid-sentence: "Thickness to 40".
    pub step: Option<TextKey>,
    /// The sheet its info button opens; `None` draws no info button.
    pub detail: Option<&'static Sheet>,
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
        detail: None,
    }
}

/// A row whose label names a page: the label is a template the page's name
/// fills (`page_words`).
pub(super) const fn page_label(group: TextKey, help: TextKey, keywords: TextKey) -> RowCopy {
    RowCopy {
        group,
        label: None,
        help: Some(help),
        keywords,
        step: None,
        detail: None,
    }
}

/// A row whose help names a page, filled the same way.
pub(super) const fn page_help(group: TextKey, label: TextKey, keywords: TextKey) -> RowCopy {
    RowCopy {
        group,
        label: Some(label),
        help: None,
        keywords,
        step: None,
        detail: None,
    }
}

impl RowCopy {
    pub(super) const fn with_step(self, step: TextKey) -> RowCopy {
        RowCopy {
            step: Some(step),
            ..self
        }
    }

    pub(super) const fn with_detail(self, sheet: &'static Sheet) -> RowCopy {
        RowCopy {
            detail: Some(sheet),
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
