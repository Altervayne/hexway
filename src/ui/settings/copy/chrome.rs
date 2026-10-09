//! The words of the settings window around its rows: the caption, the rail,
//! the page names, the buttons controls carry, the names of keys and accents,
//! and the folders About lists.

// The caption, the rail and the status line.
pub const UNDO: &str = "Undo";
pub const UNDO_STEP: &str = "Undo: {step}";
pub const REDO_STEP: &str = "Redo: {step}";
pub const FIND_A_SETTING: &str = "Find a setting";
pub const SEARCH_TITLE: &str = "Search";
pub const NOTHING_MATCHES: &str = "Nothing matches \"{query}\". Try edge, hotkey or colour.";
/// Where a search result lives, and how it follows the result's label.
pub const RESULT_PATH: &str = "{page} > {group}";
pub const RESULT_AFTER_LABEL: &str = " - {path}";

// Page names.
pub const PAGE_APPEARANCE: &str = "Appearance";
pub const PAGE_BAR: &str = "Bar";
pub const PAGE_START: &str = "Start";
pub const PAGE_HIVES: &str = "Hives";
pub const PAGE_KEYBOARD: &str = "Keyboard";
pub const PAGE_SETUP: &str = "Setup";
pub const PAGE_ABOUT: &str = "About";

// Buttons rows carry.
pub const CHANGE: &str = "Change";
pub const CLEAR: &str = "Clear";
pub const TRY_IT: &str = "Try it";
pub const OPEN: &str = "Open";
pub const USE_IT_HERE: &str = "Use it here instead";
pub const ADD_TO_BAND: &str = "+ Add";
pub const CONFIRM_YES: &str = "Enter: {verb}";
pub const CONFIRM_NO: &str = "Esc: Cancel";
pub const RESET_VERB: &str = "Reset";
pub const QUIT_VERB: &str = "Quit Hexway";

// The custom thickness field's unit, and the custom accent swatch.
pub const UNIT_DIP: &str = "DIP";
pub const CUSTOM_SWATCH: &str = "Custom";

// The curated accents.
pub const ACCENT_CORRIDOR: &str = "Corridor";
pub const ACCENT_SIGNAL: &str = "Signal";
pub const ACCENT_ION: &str = "Ion";
pub const ACCENT_VERDANT: &str = "Verdant";
pub const ACCENT_NEBULA: &str = "Nebula";
pub const ACCENT_MONO: &str = "Mono";

// The hotkey well while it records.
pub const RECORDING_PROMPT: &str = "Press a shortcut";

// The folders About lists, and the lock list's line numbers.
pub const FOLDER_SETTINGS: &str = "Settings";
pub const FOLDER_BACKUPS: &str = "Backups";
pub const FOLDER_CONFIG_FILE: &str = "config.ini";
pub const FOLDER_TRUST: &str = "Trust";
pub const LINE_NUMBER: &str = "line {number}";
pub const NO_LOCKS: &str = "config.ini sets nothing.";
