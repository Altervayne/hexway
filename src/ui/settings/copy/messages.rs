//! The settings window's sentences: what the history calls each step, what
//! the status line and the row help say, the inline confirms' questions, and
//! why a typed value is refused. A sentence with a variable part is one
//! template; its placeholders are named.

// -- Crate Imports --
use crate::ui::copy::Plural;

// Steps, as the history and the caption name them.
pub const STEP_CHOICE: &str = "{setting} to {choice}";
pub const STEP_ON: &str = "{setting} on";
pub const STEP_OFF: &str = "{setting} off";
pub const STEP_RESET_SETTING: &str = "Reset {setting}";
pub const STEP_RESET_PAGE: &str = "Reset {page}";
pub const STEP_RESET_ALL: &str = "Reset all settings";
pub const STEP_BAND_ADDED: &str = "Added {chip} to the band";
pub const STEP_BAND_REMOVED: &str = "Removed {chip} from the band";
pub const STEP_BAND_MOVED: &str = "Moved {chip} on the band";
pub const STEP_HOTKEY_SET: &str = "{hotkey} hotkey to {chord}";
pub const STEP_HOTKEY_CLEARED: &str = "{hotkey} hotkey cleared";

// The status line.
pub const SAVED: &str = "Saved";
pub const STEP_DONE: &str = "{step}.";
/// One sentence after another on the status line.
pub const THEN: &str = "{first} {next}";
pub const UNDID: &str = "Undid {step}.";
pub const REDID: &str = "Redid {step}.";
pub const SKIPPED: Plural = Plural {
    one: "1 change was skipped: it was changed since.",
    other: "{count} changes were skipped: they were changed since.",
};
pub const STILL_SET_BY_CONFIG: &str = "config.ini still sets this.";
pub const NOW_SET_BY_CONFIG: &str = "config.ini now sets this.";
pub const NOT_CHANGED: &str = "Not changed: {reason}.";
pub const NOT_WALKED_BACK: &str = "Not walked back: {reason}.";
pub const NOT_UNDONE_CHANGED_SINCE: &str = "Not undone: settings were changed since.";
pub const TOO_LARGE_TO_UNDO: &str = "{step}: done, but too large to undo.";
pub const CANNOT_SAVE: &str =
    "Hexway cannot save its settings: {reason}. Changes work until Hexway restarts.";

// Row help that replaces a row's own.
pub const SET_IN_CONFIG: &str = "Set in config.ini";
pub const SET_IN_CONFIG_BY_LINE: &str = "Set in config.ini: {line}";
pub const SET_IN_CONFIG_FOR_ONE_SCREEN: &str = "One screen keeps its own: {line}";
pub const BAND_SET_IN_CONFIG: &str = "The band is set in config.ini.";
pub const BAND_SET_IN_CONFIG_BY_LINE: &str = "The band is set in config.ini: {line}";
pub const NO_CONFIG_FILE: &str =
    "You have no config.ini. Hexway reads one from %APPDATA%\\Hexway if you make it.";
pub const QUIT_HELP_ROUTINE_RUNNING: &str = "Its bars close, and Start no longer opens until you start Hexway again from the Windows Start menu. A routine is running: it stops, and what it opened stays open.";
pub const RECORDING_HELP: &str = "Press the new shortcut. Esc cancels.";

// The inline confirms.
pub const CONFIRM_RESET_PAGE: &str = "Reset {page} to defaults?";
pub const CONFIRM_RESET_ALL: &str = "Reset every Hexway setting? A backup is taken first.";
pub const CONFIRM_QUIT: &str =
    "Quit Hexway? Its bars close, and Start no longer opens until you start Hexway again.";
pub const CONFIRM_QUIT_ROUTINE_RUNNING: &str =
    "Quit Hexway? A routine is running: it stops, and what it opened stays open.";

// Typed values refused.
pub const THICKNESS_OUT_OF_RANGE: &str = "Type a whole number from 16 to 256.";
pub const ACCENT_NOT_A_COLOUR: &str = "Type a colour as #RRGGBB.";
pub const ACCENT_TOO_DARK: &str = "Too dark: it would not stand out from the panels.";
pub const ACCENT_UNREADABLE: &str = "Text on it would be hard to read.";
pub const ACCENT_NEAR_ALERT: &str = "Too close to the alert red.";

// The band's list.
pub const BAND_CHIP_UNAVAILABLE: &str = "{chip} (unavailable here)";
pub const BAND_HAS_EVERY_CHIP: &str = "Every chip is on the band.";
pub const NO_SHORTCUT: &str = "None";

/// Why a hive switch stopped, when Hexway quits under it.
pub const QUITTING: &str = "Hexway is quitting";
