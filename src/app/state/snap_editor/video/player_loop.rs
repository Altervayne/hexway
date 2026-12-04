//! The player's loop: it parks until a command comes while paused and,
//! while playing, wakes for the next frame's time and to top the sound up.
//! Each wake reads the clock (`player_clock`), passes over frames whose
//! time has gone (a few in a row at most, so a decoder slower than the clip
//! still shows some), and puts the frame due in the slot. Commands that
//! come together are folded first. Sound is the other half
//! (`player_sound`); losing it never stalls the picture.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::player::{Orders, PlayerCommand, PlayerFrame, PlayerOutput, PlayerState, fold_commands};
use super::player_clock::{Due, PlayerClock, frame_due};
use crate::platform::{DecodedFrame, SoundOut, SoundSource, SystemEvent, VideoEditFailure, VideoSource, WorkerPoster};

/// Frames passed over in a row before one is shown though its time has gone.
const MOST_PASSED: u32 = 4;

/// The player's state on its thread.
pub(super) struct Playback {
    pub(super) path: PathBuf,
    pub(super) size: (u32, u32),
    pub(super) video: Option<VideoSource>,
    pub(super) sound: Option<SoundSource>,
    pub(super) out: Option<SoundOut>,
    /// Decoded sound not yet written out.
    pub(super) pending: Vec<i16>,
    /// The output's buffer goes on from the clock's position.
    pub(super) primed: bool,
    pub(super) sound_checked: Instant,
    /// A working output was lost: the next check opens one again.
    pub(super) sound_retry: bool,
    pub(super) clock: PlayerClock,
    /// The next frame, decoded and not yet due.
    pub(super) ahead: Option<DecodedFrame>,
    pub(super) passed: u32,
    pub(super) video_done: bool,
    /// Where the last frame shown ends.
    pub(super) end_ms: f64,
    pub(super) recovered_at: Option<Instant>,
    pub(super) state: PlayerState,
    pub(super) output: Arc<PlayerOutput>,
    pub(super) poster: WorkerPoster,
}

impl Playback {
    pub(super) fn serve(&mut self, commands: &[PlayerCommand]) -> Option<Duration> {
        let before = self.state;
        let orders = fold_commands(commands);
        if orders.release {
            self.let_go();
            self.state.released = true;
        }
        if self.video.is_some()
            && let Err(failure) = self.obey(orders)
        {
            self.recover(failure);
        }
        let wait = if self.state.playing {
            self.advance().unwrap_or_else(|failure| {
                self.recover(failure);
                self.state.playing.then_some(Duration::ZERO)
            })
        } else {
            None
        };
        self.state.position_ms = self.position();
        self.publish(before);
        wait
    }

    fn obey(&mut self, orders: Orders) -> Result<(), VideoEditFailure> {
        if let Some(size) = orders.size.filter(|size| *size != self.size)
            && let Some(video) = self.video.as_mut()
        {
            video.set_size(size)?;
            self.size = size;
            self.seek_to(self.state.position_ms, true)?;
        }
        if let Some(muted) = orders.mute {
            self.set_muted(muted);
        }
        if let Some((ms, exact)) = orders.seek {
            self.seek_to(ms as f64, exact)?;
        }
        match orders.play {
            Some(true) => self.play(),
            Some(false) => {
                self.pause();
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// Move to `ms`. While paused the frame there shows at once; while
    /// playing the seek is always exact, and the sound starts there too.
    pub(super) fn seek_to(&mut self, ms: f64, exact: bool) -> Result<(), VideoEditFailure> {
        let Some(video) = self.video.as_mut() else { return Ok(()) };
        video.seek(ms.max(0.0) as u64, exact || self.state.playing)?;
        (self.ahead, self.passed, self.video_done, self.primed, self.state.ended) = (None, 0, false, false, false);
        if self.state.playing {
            self.start_run(ms);
            return Ok(());
        }
        let frame = video.next_frame()?;
        let at = frame.as_ref().filter(|_| !exact).map_or(ms, DecodedFrame::time_ms);
        self.clock.hold(at);
        if let Some(frame) = frame {
            self.show(frame, at)?;
        }
        Ok(())
    }

    pub(super) fn play(&mut self) -> Result<(), VideoEditFailure> {
        if self.state.playing {
            return Ok(());
        }
        if self.state.ended {
            self.seek_to(0.0, true)?;
        }
        self.state.playing = true;
        let at = self.position();
        self.start_run(at);
        Ok(())
    }

    pub(super) fn pause(&mut self) {
        if !self.state.playing {
            return;
        }
        let reading = self.reading();
        self.clock.pause(reading);
        self.state.playing = false;
        self.hold_sound();
    }

    /// Show what is due now; the time until the next thing to do.
    fn advance(&mut self) -> Result<Option<Duration>, VideoEditFailure> {
        self.tend_sound();
        let position = self.position();
        loop {
            if self.ahead.is_none() && !self.video_done {
                let Some(video) = self.video.as_mut() else { return Ok(None) };
                match video.next_frame()? {
                    Some(frame) => self.ahead = Some(frame),
                    None => self.video_done = true,
                }
            }
            let Some(frame) = &self.ahead else {
                if position >= self.end_ms {
                    self.finish();
                    return Ok(None);
                }
                return Ok(Some(self.wait_for(self.end_ms - position)));
            };
            match frame_due(frame.time_ms(), frame.length_ms(), position) {
                Due::Wait(wait) => return Ok(Some(self.wait_for(wait))),
                Due::Stale if self.passed < MOST_PASSED => {
                    self.ahead = None;
                    self.passed += 1;
                }
                Due::Show | Due::Stale => {
                    if let Some(frame) = self.ahead.take() {
                        self.show(frame, position)?;
                    }
                    self.passed = 0;
                }
            }
        }
    }

    /// The play reached the end: hold there.
    fn finish(&mut self) {
        (self.state.playing, self.state.ended) = (false, true);
        self.clock.hold(self.end_ms);
        self.hold_sound();
        self.primed = false;
    }

    /// The wait for `ms`, no longer than the sound's top-up allows.
    fn wait_for(&self, ms: f64) -> Duration {
        let wait = Duration::from_secs_f64(ms.max(1.0) / 1000.0);
        self.sound_wait().map_or(wait, |top_up| wait.min(top_up))
    }

    /// Put `frame` in the slot, shown at the clock's `clock_ms`.
    fn show(&mut self, frame: DecodedFrame, clock_ms: f64) -> Result<(), VideoEditFailure> {
        let pixels = frame.pixels()?;
        let time_ms = frame.time_ms();
        self.end_ms = time_ms + frame.length_ms();
        if self.output.frames.put(PlayerFrame { pixels, time_ms, clock_ms }) {
            let _ = self.poster.post_signal(SystemEvent::PlayerFrameReady);
        }
        Ok(())
    }

    /// Store the state; a change other than the position is signalled.
    pub(super) fn publish(&self, before: PlayerState) {
        *self.output.state.lock().unwrap_or_else(PoisonError::into_inner) = self.state;
        let unmoved = |state: PlayerState| PlayerState { position_ms: 0.0, ..state };
        if unmoved(before) != unmoved(self.state) {
            let _ = self.poster.post_signal(SystemEvent::PlayerFrameReady);
        }
    }

    pub(super) fn position(&mut self) -> f64 {
        let reading = self.reading();
        self.clock.position_ms(reading)
    }
}
