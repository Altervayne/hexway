//! What an editor window holds of the recording it edits: the player that
//! decodes it and plays its sound, the file it was opened from, the size
//! the player decodes at, and where the Save dialog's answer for it lands.
//! A window that says the recording cannot be edited holds the file alone,
//! with no player.

// -- Std Imports --
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

// -- Crate Imports --
use super::output::Picked;
use super::player::{Player, PlayerCommand};

/// A recording under edit.
pub(in crate::app::state) struct VideoEditing {
    /// None for the window that says the recording cannot be edited.
    pub(in crate::app::state) player: Option<Player>,
    pub(in crate::app::state) path: PathBuf,
    /// The size the player was last asked to decode at.
    size: (u32, u32),
    /// The Save dialog's answer, once it closed.
    pub(super) picked: Rc<RefCell<Option<Picked>>>,
}

impl VideoEditing {
    pub(in crate::app::state) fn new(player: Option<Player>, path: PathBuf, size: (u32, u32)) -> VideoEditing {
        VideoEditing { player, path, size, picked: Rc::default() }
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

    /// The Save dialog's answer, taken once.
    #[expect(dead_code, reason = "the editor's Save as takes the answer once its export runs")]
    pub(in crate::app::state::snap_editor) fn take_picked(&self) -> Option<Picked> {
        self.picked.borrow_mut().take()
    }
}
