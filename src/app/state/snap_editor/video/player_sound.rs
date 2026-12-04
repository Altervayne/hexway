//! The player's sound: the recording's sound decoded a packet at a time and
//! written to the default output, whose clock then leads the picture. A
//! run starts with the output flushed and the sound sought to the clock's
//! position, unless a pause left the output's buffer going on from exactly
//! there, when it just starts again. Past the sound's end the output plays
//! silence, so its clock keeps time for the rest of the picture. Once a
//! second the output is checked: a default output that became another
//! device, or a working output lost since, is opened again at the
//! position. Any sound failure drops the output and the picture goes on by
//! the counter.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::player_clock::{ClockReading, Pace};
use super::player_loop::Playback;
use crate::platform::{SoundOut, VideoEditFailure, performance_time};

/// The longest wait between two top-ups of the output's buffer.
const TOP_UP: Duration = Duration::from_millis(10);
/// How often the output's device is checked.
const DEVICE_CHECK: Duration = Duration::from_secs(1);
/// Silence written at a time past the sound's end: 10 ms of stereo.
const SILENCE: usize = 960;
/// The performance counter's units, 100 nanoseconds, in a second.
const COUNTER_UNITS: f64 = 10_000_000.0;

impl Playback {
    /// The clocks now.
    pub(super) fn reading(&self) -> ClockReading {
        let sound = self.out.as_ref().and_then(|out| out.reading().ok()).map(|reading| reading.played);
        ClockReading { counter: performance_time() as f64 / COUNTER_UNITS, sound }
    }

    /// The longest wait while the output needs topping up.
    pub(super) fn sound_wait(&self) -> Option<Duration> {
        self.out.as_ref().map(|_| TOP_UP)
    }

    fn sound_wanted(&self) -> bool {
        self.sound.is_some() && !self.state.muted
    }

    /// Run the clock from `at`: on the sound when it plays, else on the
    /// counter.
    pub(super) fn start_run(&mut self, at: f64) {
        if self.sound_wanted() {
            match self.prime(at) {
                Ok(()) => {
                    let reading = self.reading();
                    self.clock.run_from(at, Pace::Sound, reading);
                    match self.out.as_ref().map(SoundOut::start) {
                        Some(Err(failure)) => self.lose_sound(failure),
                        _ => self.primed = true,
                    }
                    return;
                }
                Err(failure) => self.lose_sound(failure),
            }
        }
        let reading = self.reading();
        self.clock.run_from(at, Pace::Counter, reading);
    }

    /// Open the output and fill it from where the clock holds, so the next
    /// play only starts it.
    pub(super) fn prepare_sound(&mut self) {
        if !self.sound_wanted() {
            return;
        }
        let at = self.position();
        match self.prime(at) {
            Ok(()) => self.primed = true,
            Err(failure) => self.lose_sound(failure),
        }
    }

    /// The output ready to play from `at`, its buffer filled.
    fn prime(&mut self, at: f64) -> Result<(), VideoEditFailure> {
        let out = match self.out.take() {
            Some(out) => out,
            None => {
                self.primed = false;
                SoundOut::open()?
            }
        };
        if !self.primed {
            out.flush()?;
            self.pending.clear();
            if let Some(sound) = self.sound.as_mut() {
                sound.seek(at.max(0.0) as u64)?;
            }
        }
        self.out = Some(out);
        self.feed()
    }

    /// Stop the output where it is, keeping its buffer for a resume.
    pub(super) fn hold_sound(&mut self) {
        if let Some(Err(failure)) = self.out.as_ref().map(SoundOut::stop) {
            self.lose_sound(failure);
        }
    }

    /// Top the output up and, once a second, check its device.
    pub(super) fn tend_sound(&mut self) {
        if let Err(failure) = self.feed() {
            self.lose_sound(failure);
        }
        if self.sound_checked.elapsed() < DEVICE_CHECK {
            return;
        }
        self.sound_checked = Instant::now();
        let moved = self.out.as_ref().is_some_and(|out| !out.still_default());
        if moved || (self.sound_retry && self.out.is_none() && self.sound_wanted()) {
            let at = self.position();
            (self.out, self.primed, self.sound_retry) = (None, false, false);
            self.start_run(at);
        }
    }

    /// Write decoded sound, then silence past its end, until the output's
    /// buffer is full.
    fn feed(&mut self) -> Result<(), VideoEditFailure> {
        let Playback { out: Some(out), sound, pending, .. } = self else {
            return Ok(());
        };
        loop {
            if pending.is_empty() {
                if let Some(sound) = sound.as_mut().filter(|sound| !sound.ended()) {
                    sound.read(pending)?;
                }
                if pending.is_empty() {
                    pending.resize(SILENCE, 0);
                }
            }
            let written = out.write(pending)?;
            pending.drain(..written);
            if written == 0 {
                return Ok(());
            }
        }
    }

    /// Mute or unmute; a run goes on without a jump.
    pub(super) fn set_muted(&mut self, muted: bool) {
        if muted == self.state.muted {
            return;
        }
        self.state.muted = muted;
        if muted {
            (self.out, self.primed) = (None, false);
            if self.clock.running() {
                let reading = self.reading();
                self.clock.repace(Pace::Counter, reading);
            }
        } else if self.state.playing {
            let at = self.position();
            self.start_run(at);
        }
    }

    /// Drop the output after `failure`; the run goes on by the counter. An
    /// output that worked is opened again at the next check.
    pub(super) fn lose_sound(&mut self, failure: VideoEditFailure) {
        eprintln!("hexway: the player's sound stopped: {failure}");
        self.sound_retry = self.out.is_some();
        (self.out, self.primed) = (None, false);
        if self.clock.running() {
            let reading = self.reading();
            self.clock.repace(Pace::Counter, reading);
        }
    }
}
