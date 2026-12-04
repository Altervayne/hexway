//! What an editor window holds of the recording it edits: the player that
//! decodes it and plays its sound, the file it was opened from, and the size
//! the player decodes at. A window that says the recording cannot be edited
//! holds the file alone, with no player.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::player::{Player, PlayerCommand};

/// A recording under edit.
pub(in crate::app::state) struct VideoEditing {
    /// None for the window that says the recording cannot be edited.
    pub(in crate::app::state) player: Option<Player>,
    pub(in crate::app::state) path: PathBuf,
    /// The size the player was last asked to decode at.
    size: (u32, u32),
}

impl VideoEditing {
    pub(in crate::app::state) fn new(player: Option<Player>, path: PathBuf, size: (u32, u32)) -> VideoEditing {
        VideoEditing { player, path, size }
    }

    /// Ask the player to decode at `wanted` when that is not the size it
    /// was last asked for. Returns whether it was asked.
    pub(in crate::app::state) fn follow_size(&mut self, wanted: (u32, u32)) -> bool {
        let Some(player) = self.player.as_ref().filter(|_| wanted != self.size) else {
            return false;
        };
        self.size = wanted;
        player.send(PlayerCommand::Size(wanted.0, wanted.1))
    }
}
