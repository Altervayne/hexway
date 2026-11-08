//! The platform's sound capture as the `record-audio` loop sees it: one
//! device, opened on the capture's thread, its packets' times read on the
//! recording's clock, and the stop waited on between reads.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::audio_worker::{SoundSource, SoundSystem};
use crate::platform::{CapturedSound, ClockWake, FrameClock, RecordingStop, SoundCapture, SoundDevice, SoundFailure};
use crate::screen_tools::clock_units;

/// The platform's capture of one device, on the recording's clock. Made on
/// the capture's thread and never leaves it.
pub(super) struct PlatformSound {
    clock: FrameClock,
    stop: RecordingStop,
    device: SoundDevice,
    /// The recording clock's start, and the same moment on the performance
    /// counter, in 100-nanosecond units.
    started: Instant,
    counter_start: i64,
}

impl PlatformSound {
    pub(super) fn new(
        stop: RecordingStop,
        device: SoundDevice,
        (started, counter_start): (Instant, i64),
    ) -> Option<PlatformSound> {
        let clock = FrameClock::new()
            .inspect_err(|failure| eprintln!("hexway: the recording's sound has no clock: {failure}"))
            .ok()?;
        Some(PlatformSound { clock, stop, device, started, counter_start })
    }
}

impl SoundSystem for PlatformSound {
    type Source = SoundCapture;

    fn open(&mut self) -> Result<SoundCapture, SoundFailure> {
        SoundCapture::open(self.device)
    }

    fn sleep(&mut self, wait: Duration) -> bool {
        match self.clock.wait_until(Instant::now() + wait, &self.stop) {
            Ok(ClockWake::Due) => false,
            Ok(ClockWake::Stopped) => true,
            Err(failure) => {
                eprintln!("hexway: the recording's sound stops: {failure}");
                true
            }
        }
    }

    fn now(&self) -> i64 {
        clock_units(self.started.elapsed())
    }

    fn on_clock(&self, heard: i64) -> i64 {
        heard - self.counter_start
    }
}

impl SoundSource for SoundCapture {
    fn read(&mut self, into: &mut Vec<CapturedSound>) -> Result<(), SoundFailure> {
        SoundCapture::read(self, into)
    }

    fn still_default(&mut self) -> bool {
        SoundCapture::still_default(self)
    }
}
