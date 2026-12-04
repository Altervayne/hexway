//! The video editor's playback. Each editor window on a recording runs a
//! player on its own thread (`player`; the thread's start, recovery and
//! stop in `player_open`, its loop in `player_loop`, its sound in
//! `player_sound`), paced by `player_clock`: the audio clock while
//! sound plays, the performance counter otherwise. Frames reach the UI
//! through a latest-frame slot (`frame_slot`) and one idempotent signal,
//! decoded at the view's size, so a full-size frame is never held. A window
//! opens on a recording once its player has a first frame (`open`, whose
//! waiting recordings are moved on there, and `open_window`, which makes the
//! window, or the one that says the recording cannot be edited); what each
//! window keeps is `editing`, and `frames` takes what the players give into
//! their windows.

// Submodules.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing starts an export until the editor's Done does"))]
mod export_worker;
#[cfg(test)]
mod export_tests;
mod editing;
mod frame_slot;
mod frames;
mod open;
mod open_window;
mod player;
mod player_clock;
mod player_loop;
mod player_open;
mod player_sound;
#[cfg(test)]
mod player_tests;
mod plates;

pub(in crate::app::state) use editing::VideoEditing;
pub(in crate::app::state) use open::{VideoOpens, VideoRequest};
