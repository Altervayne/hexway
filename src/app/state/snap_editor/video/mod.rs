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
//! their windows. What the person asks of a player, with the dock, the keys
//! and the timeline, is carried to it by `transport`, which also pauses the
//! player of a window that loses the front. An export runs on a thread of
//! its own (`export_worker`, its sound cut by `export_sound`), and what it
//! wrote goes where Done or Save as sends it (`output`), the history
//! following (`history`). Done, Save as and
//! Retry start the export (`export_run`), and the window answers only Close,
//! Cancel and the question a close asks while it runs (`export_input`); what
//! it came to is said, acted on and noted in the history by `export_land`.

// Submodules.
mod editing;
mod export_guard;
mod export_input;
mod export_land;
mod export_request;
mod export_run;
mod export_sound;
#[cfg(test)]
mod export_tests;
mod export_worker;
mod frame_slot;
mod frames;
#[cfg(test)]
mod hide_export_tests;
mod history;
mod open;
mod open_window;
mod output;
#[cfg(test)]
mod output_tests;
mod player;
mod player_clock;
mod player_loop;
mod player_open;
mod player_sound;
#[cfg(test)]
mod player_tests;
mod plates;
mod transport;

pub(in crate::app::state) use editing::VideoEditing;
pub(in crate::app::state) use open::{VideoOpens, VideoRequest};
