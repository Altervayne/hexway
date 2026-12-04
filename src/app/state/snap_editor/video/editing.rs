//! What an editor window holds of the recording it edits: the player that
//! decodes it and plays its sound, the file it was opened from, the size
//! the player decodes at, where the Save dialog's answer for it lands, and
//! its exports (`export_run`). A window that says the recording cannot be
//! edited holds the file alone, with no player.

// -- Std Imports --
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

// -- Crate Imports --
use super::super::edit_worker::Expected;
use super::export_run::Exports;
use super::output::Picked;
use super::player::{Player, PlayerCommand};
use crate::config::module_history::EntryId;
use crate::platform::WorkerPoster;

/// A recording under edit.
pub(in crate::app::state) struct VideoEditing {
    /// None for the window that says the recording cannot be edited.
    pub(in crate::app::state) player: Option<Player>,
    pub(in crate::app::state) path: PathBuf,
    /// The size the player was last asked to decode at.
    size: (u32, u32),
    /// The Save dialog's answer, once it closed.
    pub(super) picked: Rc<RefCell<Option<Picked>>>,
    /// The export under way and what follows from the last.
    pub(super) exports: Exports,
}

impl VideoEditing {
    pub(in crate::app::state) fn new(player: Option<Player>, path: PathBuf, size: (u32, u32)) -> VideoEditing {
        VideoEditing { player, path, size, picked: Rc::default(), exports: Exports::new(None, Expected::Unchecked) }
    }

    /// This recording as it is when the window opens: its history entry,
    /// when it has one, and the file Replace may still replace.
    pub(in crate::app::state::snap_editor) fn known(mut self, history: Option<EntryId>, file: Expected) -> VideoEditing {
        self.exports = Exports::new(history, file);
        self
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
    pub(in crate::app::state::snap_editor) fn take_picked(&self) -> Option<Picked> {
        self.picked.borrow_mut().take()
    }

    /// Whether an export of this recording runs.
    pub(in crate::app::state::snap_editor) fn exports_running(&self) -> bool {
        self.exports.running()
    }

    /// Stop the export under way: it is cancelled and its partial goes.
    pub(in crate::app::state::snap_editor) fn stop_export(&mut self) {
        self.exports.stop();
    }

    /// Start a player on the recording again at `at_ms` when the one the
    /// window had let go of it for good (Replace does) or stopped (a lost
    /// device can). Whether one started.
    pub(super) fn reopen(&mut self, poster: WorkerPoster, at_ms: u64) -> bool {
        let dead = self.player.as_ref().is_some_and(|player| {
            let state = player.state();
            state.released || state.failure.is_some()
        });
        if !dead {
            return false;
        }
        match Player::start(self.path.clone(), self.size, poster) {
            Ok(player) => {
                player.send(PlayerCommand::Seek { ms: at_ms, exact: true });
                self.player = Some(player);
                true
            }
            Err(error) => {
                eprintln!("hexway: {error}; the recording has no player after its export");
                false
            }
        }
    }
}
