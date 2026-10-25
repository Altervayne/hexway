//! The words of the bar's own menu and of Hexway's own window button.

// -- Crate Imports --
use crate::locale::{PluralKey, TextKey};

/// The settings window, wherever it is named: its title, its button, the
/// menu row that opens it.
pub const HEXWAY_SETTINGS: TextKey = TextKey::new("common.hexway_settings");
pub const TASK_MANAGER: TextKey = TextKey::new("bar_menu.task_manager");
pub const MOVE_BAR: TextKey = TextKey::new("bar_menu.move_bar");
pub const HIVE_ALL_ON_SCREEN: TextKey = TextKey::new("bar_menu.hive_all_on_screen");
pub const CLOSE_WINDOW: TextKey = TextKey::new("window_menu.close_window");

/// A window's menu, from its button.
pub const PIN_TO_BAR: TextKey = TextKey::new("window_menu.pin_to_bar");
pub const UNPIN_FROM_BAR: TextKey = TextKey::new("window_menu.unpin_from_bar");
pub const PIN_TO_START: TextKey = TextKey::new("window_menu.pin_to_start");
pub const APP_ICON: TextKey = TextKey::new("window_menu.app_icon");
pub const CLOSE_ALL: PluralKey<0> = PluralKey::new("window_menu.close_all", []);
pub const CLOSE_ALL_QUESTION: PluralKey<1> =
    PluralKey::new("window_menu.close_all_question", ["name"]);
/// Why a close row cannot act: its one window runs as administrator, or some
/// of its windows do.
pub const ADMINISTRATOR_ONLY_WINDOW: TextKey = TextKey::new("window_menu.administrator_only");
pub const ADMINISTRATOR_SOME: PluralKey<0> = PluralKey::new("window_menu.administrator_some", []);
/// Why the pin row cannot act: nothing names the window's program, or its
/// app starts with options; and, on the run chip, a pin of it made since the
/// menu opened.
pub const PIN_NO_PROGRAM: TextKey = TextKey::new("window_menu.pin_no_program");
pub const PIN_WITH_OPTIONS: TextKey = TextKey::new("window_menu.pin_with_options");
pub const PIN_ALREADY: TextKey = TextKey::new("window_menu.pin_already");
