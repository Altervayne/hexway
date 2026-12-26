//! The words of the dock's Making room row: its ways, and what each does.

// -- Crate Imports --
use super::look_copy::GROUP_DOCK;
use super::row_copy::{RowCopy, copy};
use crate::locale::TextKey;

pub const DOCK_ROOM: RowCopy = copy(
    GROUP_DOCK,
    TextKey::new("settings.row.dock_room.label"),
    TextKey::new("settings.row.dock_room.help"),
    TextKey::new("settings.row.dock_room.keywords"),
)
.with_step(DOCK_ROOM_STEP);
pub const DOCK_ROOM_STEP: TextKey = TextKey::new("settings.row.dock_room.step");

/// The shelf in the top bar's middle.
pub const SHELF: RowCopy = copy(
    GROUP_DOCK,
    TextKey::new("settings.row.shelf.label"),
    TextKey::new("settings.row.shelf.help"),
    TextKey::new("settings.row.shelf.keywords"),
)
.with_step(TextKey::new("settings.row.shelf.step"));

/// The ways' names, in the row's order.
pub const DOCK_ROOM_CHOICES: [TextKey; 4] = [
    TextKey::new("settings.choice.dock_room.moves_aside"),
    TextKey::new("settings.choice.dock_room.spreads_out"),
    TextKey::new("settings.choice.dock_room.stays"),
    TextKey::new("settings.choice.dock_room.always_hides"),
];

/// What each way does, under its name.
pub const DOCK_ROOM_WORDS: [TextKey; 4] = [
    TextKey::new("settings.choice.dock_room.moves_aside_words"),
    TextKey::new("settings.choice.dock_room.spreads_out_words"),
    TextKey::new("settings.choice.dock_room.stays_words"),
    TextKey::new("settings.choice.dock_room.always_hides_words"),
];
