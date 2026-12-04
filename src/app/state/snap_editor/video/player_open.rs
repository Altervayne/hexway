//! The player's thread from start to stop: Media Foundation started first
//! and shut down last, the recording opened and its first frame shown,
//! paused, then the loop (`player_loop`) until a stop. A decode that fails
//! opens the recording again at the clock's position once; a second
//! failure soon after, or a recording that does not open, is the player's
//! failure, said in its state, and the file is let go as a release lets it
//! go. A panic on the thread is a failure too: unwinding drops the reader,
//! the sound and Media Foundation, so the file is let go, and the state says
//! the thread ended with it, so an opening window says the recording cannot
//! be edited and an open one goes on without its player.

// -- Std Imports --
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::player::{PlayerCommand, PlayerOutput, PlayerState};
use super::player_clock::PlayerClock;
use super::player_loop::Playback;
use crate::app::loop_worker::{LoopInput, serve_batches};
use crate::platform::{SoundSource, SystemEvent, VideoEditFailure, VideoEditStep, VideoSource, WorkerPoster, start_media};

/// A second failure within this long of opening again is the player's end.
const RECOVERY_SPACING: Duration = Duration::from_secs(2);

/// Run the player on the recording at `path` until a stop.
pub(super) fn run_player(
    receiver: &Receiver<LoopInput<PlayerCommand>>,
    path: PathBuf,
    size: (u32, u32),
    output: Arc<PlayerOutput>,
    poster: WorkerPoster,
) {
    let shared = Arc::clone(&output);
    guarded(&shared, poster, || {
        let media = start_media();
        let mut playback = Playback::new(path, size, output, poster);
        match &media {
            Ok(_) => playback.open(),
            Err(failure) => playback.fail(*failure),
        }
        serve_batches(receiver, |batch| playback.serve(&batch.inputs));
        // Every Media Foundation object goes before Media Foundation does.
        drop(playback);
        drop(media);
    });
}

/// Run `body`, the player's life on its thread, then say in `output` that
/// the thread ended; a panic in it is the player's failure, signalled
/// through `poster`.
pub(super) fn guarded(output: &PlayerOutput, poster: WorkerPoster, body: impl FnOnce()) {
    let ran = catch_unwind(AssertUnwindSafe(body));
    let mut state = output.state.lock().unwrap_or_else(PoisonError::into_inner);
    state.stopped = true;
    if ran.is_err() {
        eprintln!("hexway: the video player's thread panicked; its recording is let go");
        (state.playing, state.failure) = (false, Some(VideoEditFailure { step: VideoEditStep::Play, code: 0 }));
        drop(state);
        if let Err(error) = poster.post_signal(SystemEvent::PlayerFrameReady) {
            eprintln!("hexway: the video player's end could not be signalled: {error}");
        }
    }
}

impl Playback {
    fn new(path: PathBuf, size: (u32, u32), output: Arc<PlayerOutput>, poster: WorkerPoster) -> Playback {
        Playback {
            path,
            size,
            video: None,
            sound: None,
            out: None,
            pending: Vec::new(),
            primed: false,
            sound_checked: Instant::now(),
            sound_retry: false,
            clock: PlayerClock::holding(0.0),
            ahead: None,
            passed: 0,
            video_done: false,
            end_ms: 0.0,
            recovered_at: None,
            state: PlayerState::default(),
            output,
            poster,
        }
    }

    /// Open the recording and show its first frame.
    fn open(&mut self) {
        let before = self.state;
        match VideoSource::open(&self.path, Some(self.size)) {
            Ok(video) => {
                let facts = video.facts();
                (self.state.facts, self.video) = (Some(facts), Some(video));
                if facts.has_sound {
                    match SoundSource::open(&self.path) {
                        Ok(sound) => self.sound = Some(sound),
                        Err(failure) => eprintln!("hexway: the player plays a recording without its sound: {failure}"),
                    }
                }
                match self.seek_to(0.0, true) {
                    Ok(()) => self.prepare_sound(),
                    Err(failure) => self.fail(failure),
                }
            }
            Err(failure) => self.fail(failure),
        }
        self.publish(before);
    }

    /// Open the recording again at the clock's position after `failure`;
    /// a second failure soon after is the player's end.
    pub(super) fn recover(&mut self, failure: VideoEditFailure) {
        let again = self.recovered_at.is_some_and(|at| at.elapsed() < RECOVERY_SPACING);
        if again || self.video.is_none() {
            return self.fail(failure);
        }
        eprintln!("hexway: the player opens its recording again after: {failure}");
        self.recovered_at = Some(Instant::now());
        let (at, playing) = (self.position(), self.state.playing);
        self.pause();
        let reopened = VideoSource::open(&self.path, Some(self.size)).and_then(|video| {
            self.video = Some(video);
            self.seek_to(at, true)?;
            if playing { self.play() } else { Ok(()) }
        });
        if let Err(failure) = reopened {
            self.fail(failure);
        }
    }

    /// The recording cannot be played: let go of it and say why.
    fn fail(&mut self, failure: VideoEditFailure) {
        eprintln!("hexway: the player stopped: {failure}");
        self.let_go();
        self.state.failure = Some(failure);
    }

    /// Let go of the file and the sound output.
    pub(super) fn let_go(&mut self) {
        (self.video, self.sound, self.out, self.ahead) = (None, None, None, None);
        self.pending.clear();
        (self.state.playing, self.primed) = (false, false);
        self.clock.hold(self.state.position_ms);
    }
}
