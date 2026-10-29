//! The words of Start's menus and of the picture picker: a tile's, a folder
//! tile's and an app's rows, the grid's and the toolbar's, the questions and
//! verbs of their confirms, and the picker's tabs, controls and lines.

// -- Crate Imports --
use crate::locale::{PluralKey, TemplateKey, TextKey};

// Menu rows.
pub(super) const OPEN: TextKey = TextKey::new("start.menu.open");
pub(super) const RUN: TextKey = TextKey::new("start.menu.run");
pub(super) const STOP_ROUTINE: TextKey = TextKey::new("start.menu.stop_routine");
pub(super) const EDIT_ROUTINE: TextKey = TextKey::new("start.menu.edit_routine");
pub(super) const EDIT_COMMAND: TextKey = TextKey::new("start.menu.edit_command");
pub(super) const ADD_TO_SIDE: TextKey = TextKey::new("start.menu.add_to_side");
pub(super) const REMOVE_FROM_SIDE: TextKey = TextKey::new("start.menu.remove_from_side");
pub(super) const OPEN_FOLDER: TextKey = TextKey::new("start.menu.open_folder");
pub(super) const SIZE_SMALL: TextKey = TextKey::new("start.menu.size_small");
pub(super) const SIZE_MEDIUM: TextKey = TextKey::new("start.menu.size_medium");
pub(super) const SIZE_WIDE: TextKey = TextKey::new("start.menu.size_wide");
pub(super) const SIZE_LARGE: TextKey = TextKey::new("start.menu.size_large");
pub(super) const ICON_AND_IMAGE: TextKey = TextKey::new("start.menu.icon_and_image");
pub(super) const RENAME: TextKey = TextKey::new("start.menu.rename");
pub(super) const PICKED_INTO_FOLDER: TextKey = TextKey::new("start.menu.picked_into_folder");
pub(super) const REMOVE_FROM_FOLDER: TextKey = TextKey::new("start.menu.remove_from_folder");
pub(super) const UNPIN_FROM_START: TextKey = TextKey::new("start.menu.unpin_from_start");
/// Points a tile whose app is listed again under a new Start entry at it.
pub(super) const UPDATE_TILE: TemplateKey<1> = TemplateKey::new("start.menu.update_tile", ["app"]);
pub(super) const PIN_TO_START: TextKey = TextKey::new("window_menu.pin_to_start");
pub(super) const UNPIN_FOLDER: TextKey = TextKey::new("start.menu.unpin_folder");
pub(super) const UNGROUP: TextKey = TextKey::new("start.menu.ungroup");
pub(super) const SET_IN_LAUNCHER: TemplateKey<1> =
    TemplateKey::new("start.menu.set_in_launcher", ["section"]);
pub(super) const SET_IN_START_SECTION: TextKey = TextKey::new("start.menu.set_in_start_section");
pub(super) const OPEN_FILE_LOCATION: TextKey = TextKey::new("start.menu.open_file_location");
pub(super) const RUN_AS_ADMINISTRATOR: TextKey = TextKey::new("start.menu.run_as_administrator");
pub(super) const ADD_A_PAGE: TextKey = TextKey::new("start.menu.add_a_page");
pub(super) const DELETE_PAGE: TextKey = TextKey::new("start.menu.delete_page");
pub(super) const RESET_LAYOUT: TextKey = TextKey::new("start.menu.reset_layout");
pub(super) const LOCK_LAYOUT: TextKey = TextKey::new("start.menu.lock_layout");
pub(super) const DONE_EDITING: TextKey = TextKey::new("start.menu.done_editing");
pub(super) const EDIT_START: TextKey = TextKey::new("start.menu.edit_start");
pub(super) const ADD_TILE: TextKey = TextKey::new("start.menu.add_tile");
pub(super) const ADD_APP: TextKey = TextKey::new("start.menu.add_app");
pub(super) const ADD_FILE: TextKey = TextKey::new("start.menu.add_file");
pub(super) const ADD_FOLDER: TextKey = TextKey::new("start.menu.add_folder");
pub(super) const NEW_ROUTINE: TextKey = TextKey::new("start.menu.new_routine");
pub(super) const NEW_QUICK_COMMAND: TextKey = TextKey::new("start.menu.new_quick_command");
pub(super) const NEW_GROUP: TextKey = TextKey::new("start.menu.new_group");
pub(super) const NEW_LABEL: TextKey = TextKey::new("start.menu.new_label");
pub(super) const FULL_WIDTH: TextKey = TextKey::new("start.menu.full_width");
pub(super) const EDIT_TEXT: TextKey = TextKey::new("start.menu.edit_text");
pub(super) const ALIGN_LEFT: TextKey = TextKey::new("start.menu.align_left");
pub(super) const CENTRE: TextKey = TextKey::new("start.menu.centre");
pub(super) const ALIGN_RIGHT: TextKey = TextKey::new("start.menu.align_right");
pub(super) const REMOVE_LABEL: TextKey = TextKey::new("start.menu.remove_label");
pub(super) const NEW_TAB_PANEL: TextKey = TextKey::new("start.menu.new_tab_panel");
pub(super) const NEW_TAB: TextKey = TextKey::new("start.menu.new_tab");
pub(super) const RENAME_TAB: TextKey = TextKey::new("start.menu.rename_tab");
pub(super) const MOVE_LEFT: TextKey = TextKey::new("start.menu.move_left");
pub(super) const MOVE_RIGHT: TextKey = TextKey::new("start.menu.move_right");
pub(super) const REMOVE_TAB: TextKey = TextKey::new("start.menu.remove_tab");
pub(super) const REMOVE_TAB_PANEL: TextKey = TextKey::new("start.menu.remove_tab_panel");

// Confirms: their verbs and questions.
pub(super) const VERB_UNPIN: TextKey = TextKey::new("start.confirm.unpin_verb");
pub(super) const VERB_DELETE: TextKey = TextKey::new("start.confirm.delete_verb");
pub(super) const VERB_RESET: TextKey = TextKey::new("start.confirm.reset_verb");
pub(super) const UNPIN_FOLDER_QUESTION: PluralKey<0> =
    PluralKey::new("start.confirm.unpin_folder", []);
pub(super) const DELETE_PAGE_QUESTION: PluralKey<0> = PluralKey::new("start.confirm.delete_page", []);
pub(super) const RESET_LAYOUT_QUESTION: TextKey = TextKey::new("start.confirm.reset_layout");

// The picture picker.
pub(super) const PICKER_TITLE: TemplateKey<1> = TemplateKey::new("picker.title", ["name"]);
pub(super) const PICKER_RESET: TextKey = TextKey::new("picker.reset");
pub(super) const PICKER_DONE: TextKey = TextKey::new("picker.done");
/// Whom a pick is for: the tile, or its app wherever Hexway shows it.
pub(super) const PICKER_THIS_TILE: TextKey = TextKey::new("picker.this_tile");
pub(super) const PICKER_EVERYWHERE: TextKey = TextKey::new("picker.everywhere");
pub(super) const PICKER_HELP: TextKey = TextKey::new("picker.help");
pub(super) const PICKER_HELP_SHORT: TextKey = TextKey::new("picker.help_short");
pub(super) const PICKER_HELP_SHORTEST: TextKey = TextKey::new("picker.help_shortest");
pub(super) const TAB_GLYPHS: TextKey = TextKey::new("picker.tab.glyphs");
pub(super) const TAB_IMAGE: TextKey = TextKey::new("picker.tab.image");
pub(super) const TAB_RECENT: TextKey = TextKey::new("picker.tab.recent");
pub(super) const LETTERS: TextKey = TextKey::new("picker.letters");
pub(super) const PLATE: TextKey = TextKey::new("picker.plate");
pub(super) const NO_PLATE: TextKey = TextKey::new("picker.no_plate");
pub(super) const NOTHING_PICKED: TextKey = TextKey::new("picker.nothing_picked");
pub(super) const SHAPE_AS_IS: TextKey = TextKey::new("picker.shape.as_is");
pub(super) const SHAPE_ROUNDED: TextKey = TextKey::new("picker.shape.rounded");
pub(super) const SHAPE_HEXAGON: TextKey = TextKey::new("picker.shape.hexagon");
pub(super) const SHAPE_CIRCLE: TextKey = TextKey::new("picker.shape.circle");
pub(super) const PREPARING: TextKey = TextKey::new("picker.preparing");
pub(super) const FROM_THIS_PC: TextKey = TextKey::new("picker.from_this_pc");
pub(super) const CHOOSE_FILE: TextKey = TextKey::new("picker.choose_file");
pub(super) const PICTURE_LIMITS: TextKey = TextKey::new("picker.limits");
pub(super) const MODE_ICON: TextKey = TextKey::new("picker.mode.icon");
pub(super) const MODE_FILL: TextKey = TextKey::new("picker.mode.fill");
pub(super) const REMOVE: TextKey = TextKey::new("picker.remove");
pub(super) const REPLACE: TextKey = TextKey::new("picker.replace");
pub(super) const ZOOM: TextKey = TextKey::new("picker.zoom");
pub(super) const ZOOM_VALUE: TemplateKey<1> = TemplateKey::new("picker.zoom_value", ["value"]);
pub(super) const RESET_POSITION: TextKey = TextKey::new("picker.reset_position");
