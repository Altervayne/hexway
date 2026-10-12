//! The words of the Quick settings page's privacy indicators and Quiet mode
//! rows: naming the apps a device is used by, Quiet mode while presenting,
//! Quiet mode's shortcut there and on the Keyboard page, and the line that
//! says Windows' own banners need Do not disturb, with its button.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::TextKey;

const GROUP_INDICATORS: TextKey = TextKey::new("settings.group.indicators");
const GROUP_QUIET: TextKey = TextKey::new("settings.group.quiet");
const GROUP_HEXWAY_HOTKEYS: TextKey = TextKey::new("settings.group.hexway_hotkeys");
const QUIET_HOTKEY_LABEL: TextKey = TextKey::new("settings.row.quiet_hotkey.label");
const QUIET_HOTKEY_HELP: TextKey = TextKey::new("settings.row.quiet_hotkey.help");
pub const QUIET_HOTKEY_STEP: TextKey = TextKey::new("settings.row.quiet_hotkey.step");

pub const INDICATOR_APPS: RowCopy = copy(
    GROUP_INDICATORS,
    TextKey::new("settings.row.indicator_apps.label"),
    TextKey::new("settings.row.indicator_apps.help"),
    TextKey::new("settings.row.indicator_apps.keywords"),
)
.with_step(TextKey::new("settings.row.indicator_apps.step"));
pub const QUIET_PRESENTING: RowCopy = copy(
    GROUP_QUIET,
    TextKey::new("settings.row.quiet_presenting.label"),
    TextKey::new("settings.row.quiet_presenting.help"),
    TextKey::new("settings.row.quiet_presenting.keywords"),
)
.with_step(TextKey::new("settings.row.quiet_presenting.step"));
pub const QUIET_HOTKEY: RowCopy = copy(
    GROUP_QUIET,
    QUIET_HOTKEY_LABEL,
    QUIET_HOTKEY_HELP,
    TextKey::new("settings.row.quiet_hotkey.keywords"),
)
.with_step(QUIET_HOTKEY_STEP);
pub const KEYBOARD_QUIET_HOTKEY: RowCopy = copy(
    GROUP_HEXWAY_HOTKEYS,
    QUIET_HOTKEY_LABEL,
    QUIET_HOTKEY_HELP,
    TextKey::new("settings.row.keyboard_quiet_hotkey.keywords"),
)
.with_step(QUIET_HOTKEY_STEP);
pub const QUIET_WINDOWS: RowCopy = copy(
    GROUP_QUIET,
    TextKey::new("settings.row.quiet_windows.label"),
    TextKey::new("settings.row.quiet_windows.help"),
    TextKey::new("settings.row.quiet_windows.keywords"),
);
pub const OPEN_WINDOWS_SETTINGS: TextKey = TextKey::new("settings.button.open_windows_settings");
