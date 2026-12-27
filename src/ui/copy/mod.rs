//! The words Hexway shows, kept apart from the code that draws and decides:
//! each surface's copy is a table of catalog keys, a sentence with a variable
//! part is one whole template with named placeholders, and a count picks a
//! whole form. Keys and values of the ini files, and developer lines on
//! stderr, are not copy and stay where they are.

// Submodules.
mod access_label;
mod action_names;
mod badge_words;
mod connection_words;
mod console_case;
mod editor_words;
mod fit;
#[cfg(test)]
mod french_wrap_tests;
#[cfg(test)]
mod glyph_tests;
mod hexboard_words;
mod history_window_words;
mod history_words;
mod key_names;
mod magnet_words;
mod menu_names;
mod module_words;
mod overlay_words;
mod panel_words;
mod phrase;
mod places;
mod record_cursor_words;
mod record_words;
mod run_words;
mod shelf_words;
mod shell_words;
mod shown_text;
mod side_words;
mod snap_words;
mod status_words;
mod start_words;
mod tray_words;
mod video_editor_words;
mod window_names;

pub use access_label::{Access, AccessLabel};
pub use action_names::{
    BRING_BACK_TASKBAR_ACTION, CLIPBOARD_OFF_NOTE, CLIPBOARD_WELCOME_NOTE, FOCUS_END_ACTION, FOCUS_START_ACTION,
    PAUSE_CLIPBOARD_ACTION, QUICK_ACTIONS, QUIET_TURN_OFF_ACTION, RESUME_CLIPBOARD_ACTION,
    QUIET_TURN_ON_ACTION, REPLACE_TASKBAR_ACTION, builtin_name, converter_first_words, found_by_words,
};
pub use badge_words::progress_words;
pub use connection_words::*;
pub use console_case::{console_upper, upper_letter};
pub use editor_words::*;
pub use fit::fit_value;
pub use hexboard_words::*;
pub use history_window_words::*;
pub use history_words::*;
pub use module_words::*;
pub use key_names::{
    KEY_ALT, KEY_CTRL, KEY_DELETE, KEY_ENTER, KEY_ESCAPE, KEY_SHIFT, KEY_SPACE, KEY_UP_DOWN, KEY_WIN,
    KeyPart, chord_keys, combo_parts, install_legend, key_line, key_text, layout_legend, pointer_part, wheel_part,
    windows_shortcut,
};
pub use magnet_words::{ctrl_hint_words, magnet_tip};
pub use menu_names::{
    ADMINISTRATOR_ONLY_WINDOW, ADMINISTRATOR_SOME, CLOSE_ALL, CLOSE_ALL_QUESTION, CLOSE_WINDOW,
    APP_ICON, HEXWAY_SETTINGS, HIVE_ALL_ON_SCREEN, JUMP_FREQUENT, JUMP_ITEM_GONE, JUMP_MORE, JUMP_OPEN, JUMP_RECENT, JUMP_REMOVE,
    JUMP_REMOVED, JUMP_TASKS, MOVE_BAR,
    PIN_ALREADY, PIN_NO_PROGRAM, PIN_TO_BAR, PIN_TO_DOCK, PIN_TO_START, PIN_WITH_OPTIONS, TASK_MANAGER, UNPIN_FROM_BAR, UNPIN_FROM_DOCK,
    MOVE_TO_SCREEN, NOT_ANSWERING, NOTHING_HERE, OPEN_FILE_LOCATION, PINS_UPDATED, UPDATE_PIN, WINDOW_MAXIMIZE, WINDOW_MINIMIZE, WINDOW_RESTORE, WINDOW_SNAP_LEFT,
    WINDOW_SNAP_RIGHT,
};
pub use overlay_words::*;
pub use panel_words::tab_name;
pub use phrase::Phrase;
pub use places::{PLACES, offset_hours, place_name, world_clock_name, zone_name};
pub use record_cursor_words::{RECORD_MORE, clicks_tip, pointer_tip};
pub use record_words::*;
pub use shelf_words::*;
pub use run_words::{command_line, describe_run, seconds_phrase, seconds_text};
pub use shell_words::*;
pub use shown_text::{ShownText, without_marks};
pub use snap_words::*;
pub use status_words::*;
pub use tray_words::*;
pub use start_words::{
    default_name, edit_label, edit_said, folder_name, item_name, list_text, routine_name, routine_phrase,
};
pub use start_words::SENTENCES;
pub use video_editor_words::*;
pub use window_names::{
    CREATE_HIVE, FEWER_COLOURS, HIVE_ACTIVE, HIVE_ALL_OPEN, HIVE_MEMBER_NOT_OPEN, HIVE_MEMBER_OPEN,
    HIVE_NONE_OPEN, HIVE_OPEN_OF, MORE_COLOURS,
    MODE_ON_TOP,
    MODE_ONLY_THIS, NEW_WINDOW, NOT_RESPONDING, PREVIEW_MINIMIZED, TICK_A_WINDOW, TITLE_NOT_RESPONDING,
    WANTS_YOU,
};
