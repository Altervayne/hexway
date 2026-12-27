//! The words of the Start, Hives, Keyboard, Setup and About pages' rows, and
//! of their buttons and choices.

// -- Crate Imports --
use super::account_layout_copy::{
    ACCOUNT_LAYOUT_HELP, ACCOUNT_LAYOUT_KEYWORDS, ACCOUNT_LAYOUT_LABEL, ACCOUNT_LAYOUT_STEP, NOTCH_SIZE_HELP,
    NOTCH_SIZE_KEYWORDS, NOTCH_SIZE_LABEL, NOTCH_SIZE_STEP,
};
use super::row_copy::{GROUP_DEFAULTS, GROUP_HOTKEY, GROUP_RESET, RowCopy, copy, page_label};
use crate::locale::TextKey;

const GROUP_START: TextKey = TextKey::new("settings.group.start");
const GROUP_BEHAVIOUR: TextKey = TextKey::new("settings.group.behaviour");
const GROUP_BAND: TextKey = TextKey::new("settings.group.band");
const GROUP_HIVES: TextKey = TextKey::new("settings.group.hives");
const GROUP_HEXWAY_HOTKEYS: TextKey = TextKey::new("settings.group.hexway_hotkeys");
pub(super) const GROUP_WINDOWS_KEY: TextKey = TextKey::new("settings.group.windows_key");
const GROUP_FILES: TextKey = TextKey::new("settings.group.files");
const GROUP_FOLDERS: TextKey = TextKey::new("settings.group.folders");
const GROUP_LANGUAGE: TextKey = TextKey::new("settings.group.language");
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
pub const ACCOUNT_NAME: RowCopy = copy(
    GROUP_START,
    TextKey::new("settings.row.account_name.label"),
    TextKey::new("settings.row.account_name.help"),
    TextKey::new("settings.row.account_name.keywords"),
)
.with_step(TextKey::new("settings.row.account_name.step"));
pub const ACCOUNT_PICTURE: RowCopy = copy(
    GROUP_START,
    TextKey::new("settings.row.account_picture.label"),
    TextKey::new("settings.row.account_picture.help"),
    TextKey::new("settings.row.account_picture.keywords"),
)
.with_step(TextKey::new("settings.row.account_picture.step"));
pub const ACCOUNT_LAYOUT: RowCopy = copy(
    GROUP_START,
    ACCOUNT_LAYOUT_LABEL,
    ACCOUNT_LAYOUT_HELP,
    ACCOUNT_LAYOUT_KEYWORDS,
)
.with_step(ACCOUNT_LAYOUT_STEP);
pub const NOTCH_SIZE: RowCopy = copy(
    GROUP_START,
    NOTCH_SIZE_LABEL,
    NOTCH_SIZE_HELP,
    NOTCH_SIZE_KEYWORDS,
)
.with_step(NOTCH_SIZE_STEP);
/// The name and picture rows' changes, as the history names them: never a
/// name.
pub const ACCOUNT_NAME_CHANGED: TextKey = TextKey::new("settings.step.account_name");
pub const ACCOUNT_PICTURE_BUTTON: TextKey = TextKey::new("settings.button.change");
pub const ACCOUNT_NAME_PLACEHOLDER: TextKey = TextKey::new("start.account.name_placeholder");
pub const PANEL_SIDE: RowCopy = copy(
    GROUP_BAND,
    TextKey::new("settings.row.panel_side.label"),
    TextKey::new("settings.row.panel_side.help"),
    TextKey::new("settings.row.panel_side.keywords"),
)
.with_step(TextKey::new("settings.row.panel_side.step"));
pub const PANEL_SIDE_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.panel_side.left"),
    TextKey::new("settings.choice.panel_side.right"),
];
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
pub const RESET_START: RowCopy = page_label(
    GROUP_RESET,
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
pub const RESET_HIVES: RowCopy = page_label(
    GROUP_RESET,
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

// The Windows key: the two switches, the same on the Windows taskbar page and
// the Keyboard page, and the apps that keep the key. What the hook watches is
// the group's sheet.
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
)
.with_detail(&super::sheet_copy::SHORTCUTS_SHEET);
/// Win+V's own switch, on the Windows taskbar page; Hexboard's has it in a
/// group of its own.
pub const WIN_KEY_CLIPBOARD: RowCopy = copy(
    GROUP_WINDOWS_KEY,
    TextKey::new("settings.row.win_key_clipboard.label"),
    super::WIN_V_INSTEAD,
    TextKey::new("settings.row.win_key_clipboard.keywords"),
)
.with_step(TextKey::new("settings.row.win_key_clipboard.label"));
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
    detail: None,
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
    detail: None,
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
pub const WINDOWS_TASKBAR_BUTTON: TextKey = TextKey::new("settings.button.windows_taskbar");

pub const QUIT: RowCopy = copy(
    GROUP_QUIT,
    TextKey::new("settings.row.quit.label"),
    TextKey::new("settings.row.quit.help"),
    TextKey::new("settings.row.quit.keywords"),
);
pub const QUIT_BUTTON: TextKey = TextKey::new("settings.button.quit");
