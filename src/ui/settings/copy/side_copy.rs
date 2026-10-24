//! The side panel card's words: Start's own for the panel's parts, its
//! "+ Add" menu and its tools, the refusals an edit meets, and the steps the
//! list's edits make.

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};

pub const BAND_PLACES: TextKey = TextKey::new("start.side.places");
pub const BAND_TOOLS: TextKey = TextKey::new("start.side.tools");
pub const BAND_QUICK_COMMAND: TextKey = TextKey::new("start.side.quick_command");
pub const BAND_ROUTINE: TextKey = TextKey::new("start.side.routine");
pub const BAND_ICON_ROW: TextKey = TextKey::new("start.side.icon_row");
pub const BAND_DIVIDER: TextKey = TextKey::new("start.side.divider");
pub const BAND_NEW_QUICK_COMMAND: TextKey = TextKey::new("start.menu.new_quick_command");
pub const BAND_NEW_ROUTINE: TextKey = TextKey::new("start.menu.new_routine");
pub const BAND_DRAG_ACTIONS_HERE: TextKey = TextKey::new("start.side.drag_actions_here");

pub const BAND_SHOW_AS_ICON: TextKey = TextKey::new("start.side.show_as_icon");
pub const BAND_SHOW_WITH_NAME: TextKey = TextKey::new("start.side.show_with_name");
pub const BAND_MOVE_UP: TextKey = TextKey::new("start.side.move_up");
pub const BAND_MOVE_DOWN: TextKey = TextKey::new("start.side.move_down");
pub const BAND_REMOVE: TextKey = TextKey::new("start.menu.remove_from_side");
pub const BAND_REMOVE_ICON_ROW: TextKey = TextKey::new("start.side.remove_icon_row");
pub const BAND_REMOVE_DIVIDER: TextKey = TextKey::new("start.side.remove_divider");

pub const BAND_PANEL_FULL: TextKey = TextKey::new("start.side.panel_full");
pub const BAND_ROW_FULL: TextKey = TextKey::new("start.side.row_full");
pub const BAND_HELD: TextKey = TextKey::new("start.side.held");
pub const BAND_LAUNCHER: TextKey = TextKey::new("start.side.launcher");
pub const BAND_ENDS_SESSION: TextKey = TextKey::new("start.side.ends_session");

pub const STEP_ICON_ROW_ADDED: TextKey = TextKey::new("settings.step.icon_row_added");
pub const STEP_DIVIDER_ADDED: TextKey = TextKey::new("settings.step.divider_added");
pub const STEP_ICON_ROW_REMOVED: TextKey = TextKey::new("settings.step.icon_row_removed");
pub const STEP_DIVIDER_REMOVED: TextKey = TextKey::new("settings.step.divider_removed");
pub const STEP_ICON_ROW_MOVED: TextKey = TextKey::new("settings.step.icon_row_moved");
pub const STEP_DIVIDER_MOVED: TextKey = TextKey::new("settings.step.divider_moved");
pub const STEP_BAND_AS_ICON: TemplateKey<1> = TemplateKey::new("settings.step.band_as_icon", ["chip"]);
pub const STEP_BAND_WITH_NAME: TemplateKey<1> = TemplateKey::new("settings.step.band_with_name", ["chip"]);
