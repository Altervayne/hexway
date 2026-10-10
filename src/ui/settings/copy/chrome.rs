//! The words of the settings window around its rows: the caption, the rail,
//! the page names, the buttons controls carry, the names of keys and accents,
//! and the folders About lists.

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};

// The caption, the rail and the status line.
pub const UNDO: TextKey = TextKey::new("common.undo");
pub const UNDO_STEP: TemplateKey<1> = TemplateKey::new("settings.caption.undo_step", ["step"]);
pub const REDO_STEP: TemplateKey<1> = TemplateKey::new("settings.caption.redo_step", ["step"]);
pub const FIND_A_SETTING: TextKey = TextKey::new("settings.rail.find_a_setting");
pub const SEARCH_TITLE: TextKey = TextKey::new("settings.rail.search_title");
pub const NOTHING_MATCHES: TemplateKey<1> =
    TemplateKey::new("settings.search.nothing_matches", ["query"]);
/// Where a search result lives, and the result's label with it.
pub const RESULT_PATH: TemplateKey<2> =
    TemplateKey::new("settings.search.result_path", ["page", "group"]);
pub const RESULT_LABEL: TemplateKey<2> =
    TemplateKey::new("settings.search.result_label", ["label", "path"]);

// Page names.
pub const PAGE_APPEARANCE: TextKey = TextKey::new("settings.page.appearance");
pub const PAGE_BAR: TextKey = TextKey::new("settings.page.bar");
pub const PAGE_START: TextKey = TextKey::new("settings.page.start");
pub const PAGE_HIVES: TextKey = TextKey::new("settings.page.hives");
pub const PAGE_KEYBOARD: TextKey = TextKey::new("settings.page.keyboard");
pub const PAGE_SETUP: TextKey = TextKey::new("settings.page.setup");
pub const PAGE_ABOUT: TextKey = TextKey::new("settings.page.about");

// Buttons rows carry.
pub const CHANGE: TextKey = TextKey::new("settings.button.change");
pub const CLEAR: TextKey = TextKey::new("settings.button.clear");
pub const TRY_IT: TextKey = TextKey::new("settings.button.try_it");
pub const OPEN: TextKey = TextKey::new("settings.button.open");
pub const USE_IT_HERE: TextKey = TextKey::new("settings.button.use_it_here");
pub const ADD_TO_BAND: TextKey = TextKey::new("settings.button.add_to_band");
pub const ADD_APP_OR_FILE: TextKey = TextKey::new("settings.button.add_app_or_file");
pub const ADD_FOLDER: TextKey = TextKey::new("settings.button.add_folder");
pub const CONFIRM_YES: TemplateKey<1> = TemplateKey::new("common.confirm_yes", ["verb"]);
pub const CONFIRM_NO: TextKey = TextKey::new("common.confirm_no");
pub const RESET_VERB: TextKey = TextKey::new("settings.confirm.reset_verb");
pub const QUIT_VERB: TextKey = TextKey::new("settings.confirm.quit_verb");

// The custom thickness field's unit, and the custom accent swatch.
pub const UNIT_DIP: TextKey = TextKey::new("settings.unit.dip");
pub const CUSTOM_SWATCH: TextKey = TextKey::new("settings.accent.custom");

// The curated accents.
pub const ACCENT_CORRIDOR: TextKey = TextKey::new("settings.accent.corridor");
pub const ACCENT_SIGNAL: TextKey = TextKey::new("settings.accent.signal");
pub const ACCENT_ION: TextKey = TextKey::new("settings.accent.ion");
pub const ACCENT_VERDANT: TextKey = TextKey::new("settings.accent.verdant");
pub const ACCENT_NEBULA: TextKey = TextKey::new("settings.accent.nebula");
pub const ACCENT_MONO: TextKey = TextKey::new("settings.accent.mono");

// The hotkey well while it records.
pub const RECORDING_PROMPT: TextKey = TextKey::new("settings.hotkey.recording_prompt");

// The folders About lists, and the lock list's line numbers.
pub const FOLDER_SETTINGS: TextKey = TextKey::new("settings.folder.settings");
pub const FOLDER_BACKUPS: TextKey = TextKey::new("settings.folder.backups");
pub const FOLDER_CONFIG_FILE: TextKey = TextKey::new("settings.folder.config_file");
pub const FOLDER_TRUST: TextKey = TextKey::new("settings.folder.trust");
pub const LINE_NUMBER: TemplateKey<1> = TemplateKey::new("settings.locks.line_number", ["number"]);
pub const NO_LOCKS: TextKey = TextKey::new("settings.locks.none");
