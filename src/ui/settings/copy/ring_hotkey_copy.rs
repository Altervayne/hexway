//! The words of the Keyboard page's shortcut that opens the quick ring.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::TextKey;

pub const RING_HOTKEY_STEP: TextKey = TextKey::new("settings.row.ring_hotkey.step");
pub const RING_HOTKEY: RowCopy = copy(
    TextKey::new("settings.group.hexway_hotkeys"),
    TextKey::new("settings.row.ring_hotkey.label"),
    TextKey::new("settings.row.ring_hotkey.help"),
    TextKey::new("settings.row.ring_hotkey.keywords"),
)
.with_step(RING_HOTKEY_STEP);
