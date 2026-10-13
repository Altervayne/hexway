//! The words of the Start, Hives, Keyboard, Setup and About pages' rows, and
//! of their buttons and choices.

// -- Crate Imports --
use super::row_copy::{GROUP_DEFAULTS, GROUP_HOTKEY, GROUP_RESET, RowCopy, copy};
use crate::locale::TextKey;

const GROUP_START: TextKey = TextKey::new("settings.group.start");
const GROUP_BEHAVIOUR: TextKey = TextKey::new("settings.group.behaviour");
const GROUP_BAND: TextKey = TextKey::new("settings.group.band");
const GROUP_HIVES: TextKey = TextKey::new("settings.group.hives");
const GROUP_HEXWAY_HOTKEYS: TextKey = TextKey::new("settings.group.hexway_hotkeys");
const GROUP_WINDOWS_KEY: TextKey = TextKey::new("settings.group.windows_key");
const GROUP_FILES: TextKey = TextKey::new("settings.group.files");
const GROUP_FOLDERS: TextKey = TextKey::new("settings.group.folders");
const GROUP_LANGUAGE: TextKey = TextKey::new("settings.group.language");
const GROUP_WINDOWS_TASKBAR: TextKey = TextKey::new("settings.group.windows_taskbar");
const GROUP_QUIT: TextKey = TextKey::new("settings.group.quit");

const START_HOTKEY_LABEL: TextKey = TextKey::new("settings.row.start_hotkey.label");
const START_HOTKEY_HELP: TextKey = TextKey::new("settings.row.start_hotkey.help");
/// Start's shortcut, as a step names it.
pub const START_HOTKEY_STEP: TextKey = TextKey::new("settings.row.start_hotkey.step");
const PUT_BACK_LABEL: TextKey = TextKey::new("settings.row.put_back_hotkey.label");
const PUT_BACK_HELP: TextKey = TextKey::new("settings.row.put_back_hotkey.help");
/// Put back's shortcut, as a step names it.
pub const PUT_BACK_STEP: TextKey = TextKey::new("settings.row.put_back_hotkey.step");

pub const OPEN_START: RowCopy = copy(
    GROUP_START,
    TextKey::new("settings.row.open_start.label"),
    TextKey::new("settings.row.open_start.help"),
    TextKey::new("settings.row.open_start.keywords"),
);
pub const OPEN_START_BUTTON: TextKey = TextKey::new("settings.button.open_start");

pub const EDIT_LAYOUT: RowCopy = copy(
    GROUP_START,
    TextKey::new("settings.row.edit_layout.label"),
    TextKey::new("settings.row.edit_layout.help"),
    TextKey::new("settings.row.edit_layout.keywords"),
);
pub const EDIT_LAYOUT_BUTTON: TextKey = TextKey::new("settings.button.edit_layout");

pub const LOCK_LAYOUT: RowCopy = copy(
    GROUP_BEHAVIOUR,
    TextKey::new("settings.row.lock_layout.label"),
    TextKey::new("settings.row.lock_layout.help"),
    TextKey::new("settings.row.lock_layout.keywords"),
)
.with_step(TextKey::new("settings.row.lock_layout.step"));
pub const BAND: RowCopy = copy(
    GROUP_BAND,
    TextKey::new("settings.row.band.label"),
    TextKey::new("settings.row.band.help"),
    TextKey::new("settings.row.band.keywords"),
);
pub const START_HOTKEY: RowCopy = copy(
    GROUP_HOTKEY,
    START_HOTKEY_LABEL,
    START_HOTKEY_HELP,
    TextKey::new("settings.row.start_hotkey.keywords"),
)
.with_step(START_HOTKEY_STEP);
pub const RESET_START: RowCopy = copy(
    GROUP_RESET,
    TextKey::new("settings.row.reset_start.label"),
    TextKey::new("settings.row.reset_start.help"),
    TextKey::new("settings.row.reset_start.keywords"),
);

pub const HIVE_MODE: RowCopy = copy(
    GROUP_DEFAULTS,
    TextKey::new("settings.row.hive_mode.label"),
    TextKey::new("settings.row.hive_mode.help"),
    TextKey::new("settings.row.hive_mode.keywords"),
)
.with_step(TextKey::new("settings.row.hive_mode.step"));
pub const HIVE_MODE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.hive_mode.minimize_others"),
    TextKey::new("settings.choice.hive_mode.keep_others"),
];

pub const OUTLINES: RowCopy = copy(
    GROUP_DEFAULTS,
    TextKey::new("settings.row.outlines.label"),
    TextKey::new("settings.row.outlines.help"),
    TextKey::new("settings.row.outlines.keywords"),
)
.with_step(TextKey::new("settings.row.outlines.step"));
pub const MEMBER_TABS: RowCopy = copy(
    GROUP_DEFAULTS,
    TextKey::new("settings.row.member_tabs.label"),
    TextKey::new("settings.row.member_tabs.help"),
    TextKey::new("settings.row.member_tabs.keywords"),
)
.with_step(TextKey::new("settings.row.member_tabs.step"));
pub const PUT_BACK_HOTKEY: RowCopy = copy(
    GROUP_HOTKEY,
    PUT_BACK_LABEL,
    PUT_BACK_HELP,
    TextKey::new("settings.row.put_back_hotkey.keywords"),
)
.with_step(PUT_BACK_STEP);
pub const RESET_HIVES: RowCopy = copy(
    GROUP_RESET,
    TextKey::new("settings.row.reset_hives.label"),
    TextKey::new("settings.row.reset_hives.help"),
    TextKey::new("settings.row.reset_hives.keywords"),
);

pub const KEYBOARD_START_HOTKEY: RowCopy = copy(
    GROUP_HEXWAY_HOTKEYS,
    START_HOTKEY_LABEL,
    START_HOTKEY_HELP,
    TextKey::new("settings.row.keyboard_start_hotkey.keywords"),
)
.with_step(START_HOTKEY_STEP);

// The Windows key: the two switches (the Keyboard page's, and the takeover
// flow's choices, which share their words), the apps that keep the key, and
// the honest notes.
pub const WIN_KEY_START: RowCopy = copy(
    GROUP_WINDOWS_KEY,
    TextKey::new("settings.row.win_key_start.label"),
    TextKey::new("settings.row.win_key_start.help"),
    TextKey::new("settings.row.win_key_start.keywords"),
);
pub const WIN_KEY_SHORTCUTS: RowCopy = copy(
    GROUP_WINDOWS_KEY,
    TextKey::new("settings.row.win_key_shortcuts.label"),
    TextKey::new("settings.row.win_key_shortcuts.help"),
    TextKey::new("settings.row.win_key_shortcuts.keywords"),
);
/// The flow's choices say when they apply, in the flow's own words.
pub const WIN_KEY_FLOW_HELP: TextKey = TextKey::new("settings.row.win_key.flow_help");
pub const LEAVE_WIN_KEY_TO_STEP: TextKey = TextKey::new("settings.row.leave_win_key_to.step");
pub const LEAVE_WIN_KEY_TO: RowCopy = copy(
    GROUP_WINDOWS_KEY,
    TextKey::new("settings.row.leave_win_key_to.label"),
    TextKey::new("settings.row.leave_win_key_to.help"),
    TextKey::new("settings.row.leave_win_key_to.keywords"),
)
.with_step(LEAVE_WIN_KEY_TO_STEP);
/// The list could not be read back: what the field says under its row.
pub const LEAVE_WIN_KEY_TO_NOT_A_LIST: TextKey =
    TextKey::new("settings.row.leave_win_key_to.not_a_list");
pub const WIN_KEY_ADMINISTRATOR: RowCopy = copy(
    GROUP_WINDOWS_KEY,
    TextKey::new("settings.row.win_key_administrator.label"),
    TextKey::new("settings.row.win_key_administrator.help"),
    TextKey::new("settings.row.win_key_administrator.keywords"),
);
pub const WIN_KEY_WATCHED: RowCopy = copy(
    GROUP_WINDOWS_KEY,
    TextKey::new("settings.row.win_key_watched.label"),
    TextKey::new("settings.row.win_key_watched.help"),
    TextKey::new("settings.row.win_key_watched.keywords"),
);
pub const KEYBOARD_PUT_BACK_HOTKEY: RowCopy = copy(
    GROUP_HEXWAY_HOTKEYS,
    PUT_BACK_LABEL,
    PUT_BACK_HELP,
    TextKey::new("settings.row.keyboard_put_back_hotkey.keywords"),
)
.with_step(PUT_BACK_STEP);
/// A hive's hotkey row; its label is the hive's own name.
pub const HIVE_HOTKEY: RowCopy = RowCopy {
    group: GROUP_HIVES,
    label: None,
    help: Some(TextKey::new("settings.row.hive_hotkey.help")),
    keywords: TextKey::new("settings.row.hive_hotkey.keywords"),
    step: None,
};

pub const CONFIG_FILE: RowCopy = copy(
    GROUP_FILES,
    TextKey::new("settings.row.config_file.label"),
    TextKey::new("settings.row.config_file.help"),
    TextKey::new("settings.row.config_file.keywords"),
);
pub const CONFIG_FILE_BUTTON: TextKey = TextKey::new("settings.button.open_config_file");

pub const LOCKS: RowCopy = copy(
    GROUP_FILES,
    TextKey::new("settings.row.locks.label"),
    TextKey::new("settings.row.locks.help"),
    TextKey::new("settings.row.locks.keywords"),
);
pub const BACKUPS: RowCopy = copy(
    GROUP_FILES,
    TextKey::new("settings.row.backups.label"),
    TextKey::new("settings.row.backups.help"),
    TextKey::new("settings.row.backups.keywords"),
);
pub const BACKUPS_BUTTON: TextKey = TextKey::new("settings.button.open_backups");

pub const RESET_ALL: RowCopy = copy(
    GROUP_RESET,
    TextKey::new("settings.row.reset_all.label"),
    TextKey::new("settings.row.reset_all.help"),
    TextKey::new("settings.row.reset_all.keywords"),
);
/// The button that opens a reset's confirm.
pub const RESET_BUTTON: TextKey = TextKey::new("settings.button.reset");

pub const FOLDERS: RowCopy = RowCopy {
    group: GROUP_FOLDERS,
    label: Some(TextKey::new("settings.row.folders.label")),
    help: None,
    keywords: TextKey::new("settings.row.folders.keywords"),
    step: None,
};
pub const LANGUAGE: RowCopy = copy(
    GROUP_LANGUAGE,
    TextKey::new("settings.row.language.label"),
    TextKey::new("settings.row.language.help"),
    TextKey::new("settings.row.language.keywords"),
)
.with_step(TextKey::new("settings.row.language.step"));
/// The Language row's first choice; the languages follow, each in its own.
pub const LANGUAGE_FOLLOW_WINDOWS: TextKey =
    TextKey::new("settings.choice.language.follow_windows");
pub const WINDOWS_TASKBAR: RowCopy = copy(
    GROUP_WINDOWS_TASKBAR,
    TextKey::new("settings.row.windows_taskbar.label"),
    TextKey::new("settings.row.windows_taskbar.help"),
    TextKey::new("settings.row.windows_taskbar.keywords"),
);
pub const WINDOWS_TASKBAR_BUTTON: TextKey = TextKey::new("settings.button.windows_taskbar");

pub const QUIT: RowCopy = copy(
    GROUP_QUIT,
    TextKey::new("settings.row.quit.label"),
    TextKey::new("settings.row.quit.help"),
    TextKey::new("settings.row.quit.keywords"),
);
pub const QUIT_BUTTON: TextKey = TextKey::new("settings.button.quit");
