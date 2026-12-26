//! The words of the bar's own menu and of Hexway's own window button.

// -- Crate Imports --
use crate::locale::{PluralKey, TemplateKey, TextKey};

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
/// The same two on an icon that sits in a dock.
pub const PIN_TO_DOCK: TextKey = TextKey::new("window_menu.pin_to_dock");
pub const UNPIN_FROM_DOCK: TextKey = TextKey::new("window_menu.unpin_from_dock");
/// Points a pin whose app is listed again under a new Start entry at it,
/// named; the step it makes is named the same.
pub const UPDATE_PIN: TemplateKey<1> = TemplateKey::new("window_menu.update_pin", ["app"]);
pub const PIN_TO_START: TextKey = TextKey::new("window_menu.pin_to_start");
/// The program's folder with it selected: a window button's menu, a Start
/// tile's, an app's.
pub const OPEN_FILE_LOCATION: TextKey = TextKey::new("start.menu.open_file_location");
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
/// On the run chip: how many stored pins and tiles now open the installed
/// app that runs their program.
pub const PINS_UPDATED: PluralKey<0> = PluralKey::new("window_menu.pins_updated", []);

/// The menu of the window a top bar names, from the name; it closes with
/// `CLOSE_WINDOW`.
pub const WINDOW_RESTORE: TextKey = TextKey::new("window_menu.restore");
pub const WINDOW_MINIMIZE: TextKey = TextKey::new("window_menu.minimize");
pub const WINDOW_MAXIMIZE: TextKey = TextKey::new("window_menu.maximize");
pub const WINDOW_SNAP_LEFT: TextKey = TextKey::new("window_menu.snap_left");
pub const WINDOW_SNAP_RIGHT: TextKey = TextKey::new("window_menu.snap_right");
/// The one line of an app's own menu that holds nothing.
pub const NOTHING_HERE: TextKey = TextKey::new("window_menu.nothing_here");
/// Under the lines of one that did not answer as it opened.
pub const NOT_ANSWERING: TextKey = TextKey::new("window_menu.not_answering");
pub const MOVE_TO_SCREEN: TemplateKey<1> = TemplateKey::new("window_menu.move_to_screen", ["number"]);

/// A window button menu's jump list: its headings over Windows' recent and
/// frequent items and the app's tasks, a section's "more" row, a recent
/// item's own menu row, and the run chip's lines when an item cannot open
/// and once one is taken off its list.
pub const JUMP_RECENT: TextKey = TextKey::new("jump_list.recent");
pub const JUMP_FREQUENT: TextKey = TextKey::new("jump_list.frequent");
pub const JUMP_TASKS: TextKey = TextKey::new("jump_list.tasks");
pub const JUMP_MORE: PluralKey<0> = PluralKey::new("jump_list.more", []);
pub const JUMP_OPEN: TextKey = TextKey::new("jump_list.open");
pub const JUMP_REMOVE: TextKey = TextKey::new("jump_list.remove");
pub const JUMP_ITEM_GONE: TextKey = TextKey::new("jump_list.item_gone");
pub const JUMP_REMOVED: TemplateKey<1> = TemplateKey::new("jump_list.removed", ["app"]);
