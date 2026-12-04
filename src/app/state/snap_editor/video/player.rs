//! The video editor's player: a thread of its own (`snap-player`) with its
//! own Media Foundation, decoding device, reader and sound output, so
//! nothing it waits on ever holds the UI. The UI sends it commands; it
//! puts each frame it shows in the latest-frame slot and its state beside
//! it, and wakes the UI with one idempotent signal. The commands that
//! arrive together are folded, each kind's latest winning, so a drag's
//! burst of seeks costs one seek. Release lets go of the file and says so
//! in the state, which a thread about to write over the file waits on
//! (`PlayerRelease`); stop ends the thread. A thread that panics still says
//! it ended, with a failure, so nothing waits on it.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::frame_slot::FrameSlot;
use super::player_open::run_player;
use crate::app::loop_worker::{LoopInput, LoopWorker};
use crate::app::workers::WorkerSpawnError;
use crate::platform::{ImagePixels, VideoEditFailure, VideoFacts, WorkerPoster};

/// How often a release waiting on the player looks whether it let go.
const RELEASE_POLL: Duration = Duration::from_millis(10);

/// What the UI asks of the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum PlayerCommand {
    Play,
    Pause,
    /// Move to `ms`: to the frame showing it when `exact`, else to the
    /// keyframe at or before it.
    Seek { ms: u64, exact: bool },
    Mute(bool),
    /// Decode at this size from now on.
    Size(u32, u32),
    /// Let go of the file.
    Release,
}

/// A batch of commands folded: each kind's latest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct Orders {
    pub(in crate::app) release: bool,
    pub(in crate::app) size: Option<(u32, u32)>,
    pub(in crate::app) seek: Option<(u64, bool)>,
    pub(in crate::app) mute: Option<bool>,
    pub(in crate::app) play: Option<bool>,
}

/// Fold `commands`, in the order they came, into one order of each kind.
pub(in crate::app) fn fold_commands(commands: &[PlayerCommand]) -> Orders {
    let mut orders = Orders::default();
    for command in commands {
        match *command {
            PlayerCommand::Play => orders.play = Some(true),
            PlayerCommand::Pause => orders.play = Some(false),
            PlayerCommand::Seek { ms, exact } => orders.seek = Some((ms, exact)),
            PlayerCommand::Mute(muted) => orders.mute = Some(muted),
            PlayerCommand::Size(width, height) => orders.size = Some((width, height)),
            PlayerCommand::Release => orders.release = true,
        }
    }
    orders
}

/// A frame the player showed.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) struct PlayerFrame {
    pub(in crate::app) pixels: ImagePixels,
    /// When it shows, from the recording's start.
    pub(in crate::app) time_ms: f64,
    /// Where the clock was when it was put out.
    pub(in crate::app) clock_ms: f64,
}

/// What the player last said of itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::app) struct PlayerState {
    /// What the recording says of its video, once it opened.
    pub(in crate::app) facts: Option<VideoFacts>,
    pub(in crate::app) position_ms: f64,
    pub(in crate::app) playing: bool,
    pub(in crate::app) muted: bool,
    /// The play reached the end.
    pub(in crate::app) ended: bool,
    /// The recording cannot be played: it did not open, or broke and did
    /// not open again.
    pub(in crate::app) failure: Option<VideoEditFailure>,
    /// The file is let go.
    pub(in crate::app) released: bool,
    /// The player's thread has ended: stopped, or broken off by a panic.
    pub(in crate::app) stopped: bool,
}

/// What asking a player to let go of its file came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Released {
    /// It let go.
    LetGo,
    /// Its thread had ended without letting go: stopped, or broken off by a
    /// panic.
    Gone,
    /// It still held the file at the deadline.
    Held,
}

/// What the player hands the UI.
#[derive(Default)]
pub(in crate::app) struct PlayerOutput {
    pub(in crate::app) frames: FrameSlot<PlayerFrame>,
    pub(in crate::app) state: Mutex<PlayerState>,
}

/// A running player. Dropping it stops the thread.
pub(in crate::app) struct Player {
    worker: LoopWorker<PlayerCommand>,
    output: Arc<PlayerOutput>,
}

impl Player {
    /// Start a player on the recording at `path`, decoding at `size`; it
    /// shows the first frame, paused.
    pub(in crate::app) fn start(path: PathBuf, size: (u32, u32), poster: WorkerPoster) -> Result<Player, WorkerSpawnError> {
        let output = Arc::new(PlayerOutput::default());
        let shared = Arc::clone(&output);
        let worker = LoopWorker::spawn("snap-player", move |receiver, _| run_player(&receiver, path, size, shared, poster))?;
        Ok(Player { worker, output })
    }

    /// Hand the player a command. Returns false when it has stopped.
    pub(in crate::app) fn send(&self, command: PlayerCommand) -> bool {
        self.worker.send(command)
    }

    /// The newest frame not yet taken.
    pub(in crate::app) fn take_frame(&self) -> Option<PlayerFrame> {
        self.output.frames.take()
    }

    pub(in crate::app) fn state(&self) -> PlayerState {
        *self.output.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What lets another thread have the player let go of its file.
    pub(in crate::app) fn release_handle(&self) -> PlayerRelease {
        PlayerRelease { commands: self.worker.sender(), output: Arc::clone(&self.output) }
    }
}

/// A player's release, for a thread that writes over the player's file.
pub(in crate::app) struct PlayerRelease {
    commands: Sender<LoopInput<PlayerCommand>>,
    output: Arc<PlayerOutput>,
}

impl PlayerRelease {
    /// Ask the player to let go of its file, and wait until it says it has,
    /// its thread ends, or `deadline` passes.
    pub(in crate::app) fn release_by(&self, deadline: Instant) -> Released {
        let sent = self.commands.send(LoopInput::Work(PlayerCommand::Release)).is_ok();
        loop {
            let state = *self.output.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.released {
                return Released::LetGo;
            }
            if !sent || state.stopped {
                return Released::Gone;
            }
            if Instant::now() >= deadline {
                return Released::Held;
            }
            std::thread::sleep(RELEASE_POLL);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::player_open::guarded;
    use super::{Orders, PlayerCommand, PlayerOutput, PlayerRelease, PlayerState, Released, fold_commands};
    use crate::app::loop_worker::LoopWorker;
    use crate::platform::{VideoEditStep, WorkerPoster};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    fn state_of(output: &PlayerOutput) -> PlayerState {
        *output.state.lock().expect("the state")
    }

    #[test]
    fn a_player_whose_thread_panics_says_it_failed_and_a_release_finds_it_gone_never_let_go() {
        let output = Arc::new(PlayerOutput::default());
        let shared = Arc::clone(&output);
        let worker = LoopWorker::<PlayerCommand>::spawn("test-player-panic", move |_receiver, _callbacks| {
            guarded(&shared, WorkerPoster::nowhere(), || panic!("a player that breaks"));
        })
        .expect("the worker starts");
        let release = PlayerRelease { commands: worker.sender(), output: Arc::clone(&output) };
        assert_eq!(release.release_by(Instant::now() + Duration::from_secs(10)), Released::Gone);
        let state = state_of(&output);
        assert!(state.stopped && !state.released && !state.playing, "{state:?}");
        assert_eq!(state.failure.map(|failure| failure.step), Some(VideoEditStep::Play), "an opening says it cannot be edited");
        let ended = PlayerOutput::default();
        guarded(&ended, WorkerPoster::nowhere(), || {});
        assert!(state_of(&ended).stopped && state_of(&ended).failure.is_none(), "a stop is no failure");
    }

    #[test]
    fn a_burst_of_seeks_folds_to_the_latest_and_each_kind_keeps_its_own() {
        let commands = [
            PlayerCommand::Seek { ms: 100, exact: false },
            PlayerCommand::Play,
            PlayerCommand::Seek { ms: 200, exact: false },
            PlayerCommand::Mute(true),
            PlayerCommand::Seek { ms: 250, exact: true },
            PlayerCommand::Pause,
            PlayerCommand::Size(960, 540),
        ];
        let orders = fold_commands(&commands);
        assert_eq!(
            orders,
            Orders { release: false, size: Some((960, 540)), seek: Some((250, true)), mute: Some(true), play: Some(false) }
        );
        assert_eq!(fold_commands(&[]), Orders::default(), "nothing asked, nothing done");
        assert!(fold_commands(&[PlayerCommand::Release, PlayerCommand::Play]).release, "a release is never folded away");
    }
}
