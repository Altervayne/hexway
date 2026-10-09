//! The words of one settings row: its group heading, its label, its help
//! line, and the further words search finds it by, Windows' own among them.

/// One row's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowCopy {
    pub group: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    /// Space-separated words search also finds the row by.
    pub keywords: &'static str,
}

pub(super) const fn copy(
    group: &'static str,
    label: &'static str,
    help: &'static str,
    keywords: &'static str,
) -> RowCopy {
    RowCopy {
        group,
        label,
        help,
        keywords,
    }
}

// Group headings shared by several pages.
pub const GROUP_RESET: &str = "Reset";
pub const GROUP_HOTKEY: &str = "Hotkey";
pub const GROUP_DEFAULTS: &str = "Defaults";

/// The help line under every page reset.
pub const RESET_PAGE_HELP: &str = "Settings set by config.ini stay as they are.";
