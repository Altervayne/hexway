//! The words of the Keyboard page's shortcut that steps the keyboard through
//! the top bar, the shelf and the dock.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::TextKey;

pub const STEP_HOTKEY_STEP: TextKey = TextKey::new("settings.row.step_hotkey.step");
pub const STEP_HOTKEY: RowCopy = copy(
    TextKey::new("settings.group.hexway_hotkeys"),
    TextKey::new("settings.row.step_hotkey.label"),
    TextKey::new("settings.row.step_hotkey.help"),
    TextKey::new("settings.row.step_hotkey.keywords"),
)
.with_step(STEP_HOTKEY_STEP);
