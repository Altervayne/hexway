//! The settings window's sentences: what the history calls each step, what
//! the status line and the row help say, the inline confirms' questions, and
//! why a typed value is refused. A sentence with a variable part is one
//! template; its placeholders are named.

// -- Crate Imports --
use crate::locale::{PluralKey, TemplateKey, TextKey};

// Steps, as the history and the caption name them.
pub const STEP_CHOICE: TemplateKey<2> =
    TemplateKey::new("settings.step.choice", ["setting", "choice"]);
pub const STEP_ON: TemplateKey<1> = TemplateKey::new("settings.step.on", ["setting"]);
pub const STEP_OFF: TemplateKey<1> = TemplateKey::new("settings.step.off", ["setting"]);
pub const STEP_RESET_SETTING: TemplateKey<1> =
    TemplateKey::new("settings.step.reset_setting", ["setting"]);
pub const STEP_RESET_PAGE: TemplateKey<1> = TemplateKey::new("settings.step.reset_page", ["page"]);
pub const STEP_RESET_ALL: TextKey = TextKey::new("settings.step.reset_all");
pub const STEP_BAND_ADDED: TemplateKey<1> = TemplateKey::new("settings.step.band_added", ["chip"]);
pub const STEP_BAND_REMOVED: TemplateKey<1> =
    TemplateKey::new("settings.step.band_removed", ["chip"]);
pub const STEP_BAND_MOVED: TemplateKey<1> = TemplateKey::new("settings.step.band_moved", ["chip"]);
pub const STEP_HOTKEY_SET: TemplateKey<2> =
    TemplateKey::new("settings.step.hotkey_set", ["hotkey", "chord"]);
pub const STEP_HOTKEY_CLEARED: TemplateKey<1> =
    TemplateKey::new("settings.step.hotkey_cleared", ["hotkey"]);

// The status line.
pub const SAVED: TextKey = TextKey::new("settings.status.saved");
pub const STEP_DONE: TemplateKey<1> = TemplateKey::new("settings.status.done", ["step"]);
/// One sentence after another on the status line.
pub const THEN: TemplateKey<2> = TemplateKey::new("settings.status.then", ["first", "next"]);
pub const UNDID: TemplateKey<1> = TemplateKey::new("settings.status.undid", ["step"]);
pub const REDID: TemplateKey<1> = TemplateKey::new("settings.status.redid", ["step"]);
pub const SKIPPED: PluralKey<0> = PluralKey::new("settings.status.skipped", []);
pub const STILL_SET_BY_CONFIG: TextKey = TextKey::new("settings.status.still_set_by_config");
pub const NOW_SET_BY_CONFIG: TextKey = TextKey::new("settings.status.now_set_by_config");
pub const NOT_CHANGED: TemplateKey<1> = TemplateKey::new("settings.status.not_changed", ["reason"]);
pub const NOT_WALKED_BACK: TemplateKey<1> =
    TemplateKey::new("settings.status.not_walked_back", ["reason"]);
pub const NOT_UNDONE_CHANGED_SINCE: TextKey =
    TextKey::new("settings.status.not_undone_changed_since");
pub const TOO_LARGE_TO_UNDO: TemplateKey<1> =
    TemplateKey::new("settings.status.too_large_to_undo", ["step"]);
pub const CANNOT_SAVE: TemplateKey<1> = TemplateKey::new("settings.status.cannot_save", ["reason"]);

// Row help that replaces a row's own.
pub const SET_IN_CONFIG: TextKey = TextKey::new("settings.lock.set_in_config");
pub const SET_IN_CONFIG_BY_LINE: TemplateKey<1> =
    TemplateKey::new("settings.lock.set_in_config_by_line", ["line"]);
pub const SET_IN_CONFIG_FOR_ONE_SCREEN: TemplateKey<1> =
    TemplateKey::new("settings.lock.one_screen", ["line"]);
pub const BAND_SET_IN_CONFIG: TextKey = TextKey::new("settings.lock.band");
pub const BAND_SET_IN_CONFIG_BY_LINE: TemplateKey<1> =
    TemplateKey::new("settings.lock.band_by_line", ["line"]);
pub const NO_CONFIG_FILE: TextKey = TextKey::new("settings.help.no_config_file");
pub const QUIT_HELP_ROUTINE_RUNNING: TextKey = TextKey::new("settings.help.quit_routine_running");
pub const RECORDING_HELP: TextKey = TextKey::new("settings.help.recording");
pub const LANGUAGE_CHOSEN_WITHOUT_CATALOG: TemplateKey<1> =
    TemplateKey::new("settings.help.language_without_catalog", ["tag"]);

// The inline confirms.
pub const CONFIRM_RESET_PAGE: TemplateKey<1> =
    TemplateKey::new("settings.confirm.reset_page", ["page"]);
pub const CONFIRM_RESET_ALL: TextKey = TextKey::new("settings.confirm.reset_all");
pub const CONFIRM_QUIT: TextKey = TextKey::new("settings.confirm.quit");
pub const CONFIRM_QUIT_ROUTINE_RUNNING: TextKey =
    TextKey::new("settings.confirm.quit_routine_running");

// Typed values refused.
pub const THICKNESS_OUT_OF_RANGE: TextKey = TextKey::new("settings.refusal.thickness_range");
pub const ACCENT_NOT_A_COLOUR: TextKey = TextKey::new("settings.refusal.accent_not_a_colour");
pub const ACCENT_TOO_DARK: TextKey = TextKey::new("settings.refusal.accent_too_dark");
pub const ACCENT_UNREADABLE: TextKey = TextKey::new("settings.refusal.accent_unreadable");
pub const ACCENT_NEAR_ALERT: TextKey = TextKey::new("settings.refusal.accent_near_alert");

// The band's list.
pub const BAND_CHIP_UNAVAILABLE: TemplateKey<1> =
    TemplateKey::new("settings.band.chip_unavailable", ["chip"]);
pub const BAND_HAS_EVERY_CHIP: TextKey = TextKey::new("settings.band.has_every_chip");
pub const NO_SHORTCUT: TextKey = TextKey::new("settings.hotkey.none");

/// Why a hive switch stopped, when Hexway quits under it.
pub const QUITTING: TextKey = TextKey::new("hive.stop_reason.quitting");
