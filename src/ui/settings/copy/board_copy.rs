//! The words of Hexboard's page: what is kept and how long, what stays
//! private, the apps left out and what is stored. The question before copies
//! are kept, and the one before the history is cleared, are the panel's own.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy, page_help};
use crate::locale::{PluralKey, TemplateKey, TextKey};

pub const GROUP_HEXBOARD: TextKey = TextKey::new("settings.group.hexboard");
const GROUP_KEEPING: TextKey = TextKey::new("settings.group.board_keeping");
const GROUP_LENGTH: TextKey = TextKey::new("settings.group.board_length");
const GROUP_PRIVACY: TextKey = TextKey::new("settings.group.board_privacy");
const GROUP_APPS: TextKey = TextKey::new("settings.group.board_apps");
const GROUP_STORAGE: TextKey = TextKey::new("settings.group.board_storage");

pub const BOARD_KEEP: RowCopy = copy(
    GROUP_KEEPING,
    TextKey::new("settings.row.board_keep.label"),
    TextKey::new("settings.row.board_keep.help"),
    TextKey::new("settings.row.board_keep.keywords"),
);
/// Its help while copies are not kept.
pub const BOARD_KEEP_OFF: TextKey = TextKey::new("settings.row.board_keep.off");

pub const BOARD_HOTKEY: RowCopy = copy(
    GROUP_KEEPING,
    TextKey::new("settings.row.board_shortcut.label"),
    TextKey::new("settings.row.board_shortcut.help"),
    TextKey::new("settings.row.board_shortcut.keywords"),
)
.with_step(super::hotkey_copy::BOARD_HOTKEY_STEP);

/// What Win+V opens Hexboard in place of, on the panel's welcome too.
pub const WIN_V_INSTEAD: TextKey = TextKey::new("settings.row.win_key_clipboard.help");
/// Win+V's own switch, as on the Windows taskbar page, in this page's group.
pub const BOARD_WIN_V: RowCopy = RowCopy { group: GROUP_KEEPING, ..super::WIN_KEY_CLIPBOARD };

pub const BOARD_OPENS: RowCopy = copy(
    GROUP_KEEPING,
    TextKey::new("settings.row.board_opens.label"),
    TextKey::new("settings.row.board_opens.help"),
    TextKey::new("settings.row.board_opens.keywords"),
)
.with_step(TextKey::new("settings.row.board_opens.step"));
pub const BOARD_OPENS_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.board_opens.hexboard"),
    TextKey::new("settings.choice.board_opens.windows"),
];

pub const BOARD_KEEP_IMAGES: RowCopy = copy(
    GROUP_KEEPING,
    TextKey::new("settings.row.board_images.label"),
    TextKey::new("settings.row.board_images.help"),
    TextKey::new("settings.row.board_images.keywords"),
)
.with_step(TextKey::new("settings.row.board_images.step"));

pub const BOARD_KEEP_FILES: RowCopy = copy(
    GROUP_KEEPING,
    TextKey::new("settings.row.board_files.label"),
    TextKey::new("settings.row.board_files.help"),
    TextKey::new("settings.row.board_files.keywords"),
)
.with_step(TextKey::new("settings.row.board_files.step"));

pub const BOARD_KEEP_FORMATTING: RowCopy = copy(
    GROUP_KEEPING,
    TextKey::new("settings.row.board_formatting.label"),
    TextKey::new("settings.row.board_formatting.help"),
    TextKey::new("settings.row.board_formatting.keywords"),
)
.with_step(TextKey::new("settings.row.board_formatting.step"));

pub const BOARD_ITEMS: RowCopy = copy(
    GROUP_LENGTH,
    TextKey::new("settings.row.board_items.label"),
    TextKey::new("settings.row.board_items.help"),
    TextKey::new("settings.row.board_items.keywords"),
)
.with_step(TextKey::new("settings.row.board_items.step"));
pub const BOARD_ITEMS_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.board_items.twenty"),
    TextKey::new("settings.choice.board_items.fifty"),
    TextKey::new("settings.choice.board_items.hundred"),
    TextKey::new("settings.choice.board_items.two_hundred"),
    TextKey::new("settings.choice.board_items.five_hundred"),
];

pub const BOARD_AGE: RowCopy = copy(
    GROUP_LENGTH,
    TextKey::new("settings.row.board_age.label"),
    TextKey::new("settings.row.board_age.help"),
    TextKey::new("settings.row.board_age.keywords"),
)
.with_step(TextKey::new("settings.row.board_age.step"));
/// The help of the limit that asks, after it was lowered: how many items go,
/// and when.
pub const BOARD_PAST_LIMITS: PluralKey<0> = PluralKey::new("settings.row.board_past_limits", []);
pub const BOARD_AGE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.board_age.day"),
    TextKey::new("settings.choice.board_age.week"),
    TextKey::new("settings.choice.board_age.month"),
    TextKey::new("settings.choice.board_age.quarter"),
    TextKey::new("settings.choice.board_age.always"),
];

pub const BOARD_PAUSE: RowCopy = copy(
    GROUP_PRIVACY,
    TextKey::new("settings.row.board_pause.label"),
    TextKey::new("settings.row.board_pause.help"),
    TextKey::new("settings.row.board_pause.keywords"),
);
/// Why the pause waits: there is nothing to pause.
pub const BOARD_PAUSE_WAITS: TextKey = TextKey::new("settings.row.board_pause.waits");
pub const BOARD_PAUSE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.board_pause.off"),
    TextKey::new("settings.choice.board_pause.half_hour"),
    TextKey::new("settings.choice.board_pause.hour"),
    TextKey::new("settings.choice.board_pause.resumed"),
];

pub const BOARD_PREVIEWS: RowCopy = copy(
    GROUP_PRIVACY,
    TextKey::new("settings.row.board_previews.label"),
    TextKey::new("settings.row.board_previews.help"),
    TextKey::new("settings.row.board_previews.keywords"),
)
.with_step(TextKey::new("settings.row.board_previews.step"));
pub const BOARD_PREVIEWS_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.board_previews.presenting"),
    TextKey::new("settings.choice.board_previews.always"),
    TextKey::new("settings.choice.board_previews.never"),
];

pub const BOARD_WINDOWS_ON: RowCopy = copy(
    GROUP_PRIVACY,
    TextKey::new("settings.row.board_windows_on.label"),
    TextKey::new("settings.row.board_windows_on.help"),
    TextKey::new("settings.row.board_windows_on.keywords"),
);

pub const BOARD_WINDOWS_OFF: RowCopy = copy(
    GROUP_PRIVACY,
    TextKey::new("settings.row.board_windows_off.label"),
    TextKey::new("settings.row.board_windows_off.help"),
    TextKey::new("settings.row.board_windows_off.keywords"),
);

pub const BOARD_WHILE_RUNNING: RowCopy = page_help(
    GROUP_PRIVACY,
    TextKey::new("settings.row.board_running.label"),
    TextKey::new("settings.row.board_running.keywords"),
);

pub const BOARD_APPS: RowCopy = page_help(
    GROUP_APPS,
    TextKey::new("settings.row.board_apps.label"),
    TextKey::new("settings.row.board_apps.keywords"),
);
/// An app's button, what the list says with none, and the step that takes one
/// off it. `{app}`: its name.
pub const BOARD_APP_REMOVE: TextKey = TextKey::new("settings.row.board_apps.remove");
pub const BOARD_NO_APP: TextKey = TextKey::new("settings.row.board_apps.none");
pub const BOARD_APP_REMOVED: TemplateKey<1> = TemplateKey::new("settings.row.board_apps.removed", ["app"]);

pub const BOARD_ADD_APP: RowCopy = copy(
    GROUP_APPS,
    TextKey::new("settings.row.board_add_app.label"),
    TextKey::new("settings.row.board_add_app.help"),
    TextKey::new("settings.row.board_add_app.keywords"),
);
pub const BOARD_ADD_APP_BUTTON: TextKey = TextKey::new("settings.button.board_add_app");

pub const BOARD_OPEN_APPS: RowCopy = page_help(
    GROUP_APPS,
    TextKey::new("settings.row.board_open_apps.label"),
    TextKey::new("settings.row.board_open_apps.keywords"),
);
pub const BOARD_APP_ADD: TextKey = TextKey::new("settings.row.board_open_apps.add");
pub const BOARD_NO_OPEN_APP: TextKey = TextKey::new("settings.row.board_open_apps.none");

pub const BOARD_BROWSE: RowCopy = copy(
    GROUP_APPS,
    TextKey::new("settings.row.board_browse.label"),
    TextKey::new("settings.row.board_browse.help"),
    TextKey::new("settings.row.board_browse.keywords"),
);
pub const BOARD_BROWSE_BUTTON: TextKey = TextKey::new("settings.button.board_browse");
/// The file picked is no program.
pub const BOARD_NOT_A_PROGRAM: TextKey = TextKey::new("settings.row.board_browse.refused");

pub const BOARD_STORED: RowCopy = page_help(
    GROUP_STORAGE,
    TextKey::new("settings.row.board_stored.label"),
    TextKey::new("settings.row.board_stored.keywords"),
);
/// What is stored; the form follows the number of items. `{size}`: theirs.
pub const BOARD_STORED_NOW: PluralKey<1> = PluralKey::new("settings.row.board_stored.now", ["size"]);
pub const BOARD_NOTHING_STORED: TextKey = TextKey::new("settings.row.board_stored.none");
pub const BOARD_NOT_READ: TextKey = TextKey::new("settings.row.board_stored.not_read");
pub const BOARD_CLEAR_BUTTON: TextKey = TextKey::new("settings.button.board_clear");
