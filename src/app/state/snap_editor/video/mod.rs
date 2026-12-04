//! The video editor's playback. Each editor window on a recording runs a
//! player on its own thread (`player`; the thread's start, recovery and
//! stop in `player_open`, its loop in `player_loop`, its sound in
//! `player_sound`), paced by `player_clock`: the audio clock while
//! sound plays, the performance counter otherwise. Frames reach the UI
//! through a latest-frame slot (`frame_slot`) and one idempotent signal,
//! decoded at the view's size, so a full-size frame is never held.

// Submodules.
mod frame_slot;
mod player;
mod player_clock;
mod player_loop;
mod player_open;
mod player_sound;
#[cfg(test)]
mod player_tests;
