//! The words of the Keyboard page's shortcut that opens the modules' history.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::TextKey;

pub const HISTORY_HOTKEY_STEP: TextKey = TextKey::new("settings.row.history_hotkey.step");
pub const HISTORY_HOTKEY: RowCopy = copy(
    TextKey::new("settings.group.hexway_hotkeys"),
    TextKey::new("settings.row.history_hotkey.label"),
    TextKey::new("settings.row.history_hotkey.help"),
    TextKey::new("settings.row.history_hotkey.keywords"),
)
.with_step(HISTORY_HOTKEY_STEP);
