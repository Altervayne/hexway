//! The real recording thread as a run sees it: its frame clock, the stop,
//! the platform's recorder, and a `record-audio` thread for each sound
//! source recorded. The clock starts when the host is made, before the
//! recorder opens; each sound thread is handed the same start on the
//! performance counter, so every packet is stamped on the clock the frames
//! are ticked on, and so is every click the mouse hook hears.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::RecordTo;
use super::audio_worker::SoundWorker;
use super::platform_sound::PlatformSound;
use super::record_clicks::{ClickFeed, PlatformClicks};
use super::record_run::{RecordingEngine, RecordingHost};
use super::record_sound::SoundFeed;
#[cfg(not(test))]
use crate::platform::default_recordings_folder;
use crate::platform::{
    ClickSource, ClockWake, EncoderProbe, FrameClock, FrameNews, RecordingFailure, RecordingSetup, RecordingStop,
    RingMark, ScreenRecorder, ScreenRectangle, SoundDevice, free_space, lower_thread_priority, performance_time, probe_video_encoders,
    screen_present,
};
use crate::screen_tools::clock_units;

/// The real recording thread: its frame clock, the stop, and the platform's
/// recorder. Made on the thread and never leaves it.
pub(super) struct PlatformHost {
    clock: FrameClock,
    stop: RecordingStop,
    started: Instant,
}

impl PlatformHost {
    pub(super) fn new(stop: RecordingStop) -> Result<PlatformHost, RecordingFailure> {
        Ok(PlatformHost { clock: FrameClock::new()?, stop, started: Instant::now() })
    }

    /// The clock's start on the performance counter: now on both, less the
    /// time since.
    fn counter_start(&self) -> i64 {
        performance_time() - clock_units(self.started.elapsed())
    }
}

impl RecordingHost for PlatformHost {
    type Engine = ScreenRecorder;

    fn folder(&mut self, place: &RecordTo) -> Option<PathBuf> {
        match place {
            #[cfg(not(test))]
            RecordTo::Recordings(name) => default_recordings_folder(name),
            // A test never makes a folder in the real Videos folder.
            #[cfg(test)]
            RecordTo::Recordings(_) => None,
            RecordTo::Chosen(folder) => Some(folder.clone()),
        }
    }

    fn free_space(&mut self, folder: &Path) -> Option<u64> {
        free_space(folder)
    }

    fn screen_present(&mut self, screen: ScreenRectangle) -> bool {
        screen_present(screen)
    }

    fn probe(&mut self) -> Result<EncoderProbe, RecordingFailure> {
        probe_video_encoders()
    }

    fn lower_priority(&mut self) {
        lower_thread_priority();
    }

    fn open(&mut self, setup: &RecordingSetup) -> Result<ScreenRecorder, RecordingFailure> {
        ScreenRecorder::open(setup)
    }

    fn start_sound(&mut self, device: SoundDevice) -> SoundFeed {
        let (sender, packets) = channel();
        let (started, counter_start) = (self.started, self.counter_start());
        let opened = Arc::new(AtomicBool::new(false));
        let thread_opened = Arc::clone(&opened);
        let make = move |stop| PlatformSound::new(stop, device, (started, counter_start));
        let worker = SoundWorker::spawn(device, (sender, thread_opened), make);
        SoundFeed { packets, worker, opened }
    }

    fn start_clicks(&mut self) -> Result<Box<dyn ClickFeed>, RecordingFailure> {
        let source = ClickSource::start()?;
        Ok(Box::new(PlatformClicks { source, counter_start: self.counter_start() }))
    }

    fn wait_until(&mut self, due: Duration) -> Result<ClockWake, RecordingFailure> {
        self.clock.wait_until(self.started + due, &self.stop)
    }

    fn now(&self) -> Duration {
        self.started.elapsed()
    }
}

impl RecordingEngine for ScreenRecorder {
    fn take_newest_frame(&mut self) -> Result<FrameNews, RecordingFailure> {
        ScreenRecorder::take_newest_frame(self)
    }

    fn hold_frame(&mut self, time: i64, marks: &[RingMark]) -> Result<(), RecordingFailure> {
        ScreenRecorder::hold_frame(self, time, marks)
    }

    fn write_held(&mut self, length: i64) -> Result<(), RecordingFailure> {
        ScreenRecorder::write_held(self, length)
    }

    fn frame_age(&self) -> Option<i64> {
        ScreenRecorder::frame_age(self)
    }

    fn has_sound(&self) -> bool {
        ScreenRecorder::has_sound(self)
    }

    fn draws_rings(&self) -> bool {
        ScreenRecorder::draws_rings(self)
    }

    fn write_sound(&mut self, time: i64, length: i64, samples: &[i16]) -> Result<(), RecordingFailure> {
        ScreenRecorder::write_sound(self, time, length, samples)
    }

    fn finish(self) -> Result<(), RecordingFailure> {
        ScreenRecorder::finish(self)
    }
}
