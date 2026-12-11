//! The account layout row's words: its label, help, search words and
//! history step, the name of each layout, and the note under the notch while
//! the bar is on top of the screen. The notch's picture size row's words and
//! its three sizes.

// -- Crate Imports --
use crate::locale::TextKey;

pub const ACCOUNT_LAYOUT_LABEL: TextKey = TextKey::new("settings.row.account_layout.label");
pub const ACCOUNT_LAYOUT_HELP: TextKey = TextKey::new("settings.row.account_layout.help");
pub const ACCOUNT_LAYOUT_KEYWORDS: TextKey = TextKey::new("settings.row.account_layout.keywords");
pub const ACCOUNT_LAYOUT_STEP: TextKey = TextKey::new("settings.row.account_layout.step");
pub const ACCOUNT_LAYOUT_NO_TOP_BAR: TextKey = TextKey::new("settings.row.account_layout.no_top_bar");

/// The layouts' names, in the order the row lists them.
pub const ACCOUNT_LAYOUT_CHOICES: [TextKey; 7] = [
    TextKey::new("settings.choice.account_layout.compact"),
    TextKey::new("settings.choice.account_layout.row"),
    TextKey::new("settings.choice.account_layout.stacked"),
    TextKey::new("settings.choice.account_layout.two_lines"),
    TextKey::new("settings.choice.account_layout.notch"),
    TextKey::new("settings.choice.account_layout.search"),
    TextKey::new("settings.choice.account_layout.footer"),
];

pub const NOTCH_SIZE_LABEL: TextKey = TextKey::new("settings.row.notch_size.label");
pub const NOTCH_SIZE_HELP: TextKey = TextKey::new("settings.row.notch_size.help");
pub const NOTCH_SIZE_KEYWORDS: TextKey = TextKey::new("settings.row.notch_size.keywords");
pub const NOTCH_SIZE_STEP: TextKey = TextKey::new("settings.row.notch_size.step");

/// The notch's picture sizes, smallest first.
pub const NOTCH_SIZE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.notch_size.small"),
    TextKey::new("settings.choice.notch_size.medium"),
    TextKey::new("settings.choice.notch_size.large"),
];
