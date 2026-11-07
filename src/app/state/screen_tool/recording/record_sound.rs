//! The sound side of a recording's run, on the recording thread. The
//! capture's packets come by channel; each tick takes them, tells the sound
//! track what the video's timeline now holds or passed in a pause, how far
//! the video's frames trail their ticks, and when the mute changed, and
//! writes what has found its place in the file (`AudioFill`). A muted track
//! stays and records silence. At the end the capture's stop is raised
//! without waiting, what has come is written up to the video's end, and the
//! capture's thread is let go only once the file is finished, so a capture
//! stuck in Windows never holds the file.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::Duration;

// -- Crate Imports --
use super::RecordingControls;
use super::audio_worker::SoundWorker;
use super::record_run::RecordingEngine;
use crate::platform::RecordingFailure;
use crate::screen_tools::{AudioFill, FrameLag, RecordTimeline, SoundPacket, clock_units};

/// The packets of a recording's sound capture, and the thread making them.
/// A capture whose thread could not start has none: its track is silence.
pub(super) struct SoundFeed {
    pub(super) packets: Receiver<SoundPacket>,
    pub(super) worker: Option<SoundWorker>,
    /// Set once the capture has opened.
    pub(super) opened: Arc<AtomicBool>,
}

/// How a run's sound ended.
pub(super) struct SoundEnd {
    pub(super) written: Result<(), RecordingFailure>,
    /// The capture opened at some point: some sound may be in the file.
    pub(super) opened: bool,
    /// The capture's thread, its stop raised, to let go once the file is
    /// finished.
    pub(super) thread: Option<SoundWorker>,
}

/// A run's sound track, from its feed to the file.
pub(super) struct SoundRun {
    feed: SoundFeed,
    fill: AudioFill,
    lag: FrameLag,
    muted: bool,
}

impl SoundRun {
    pub(super) fn new(feed: SoundFeed) -> SoundRun {
        SoundRun { feed, fill: AudioFill::new(), lag: FrameLag::default(), muted: false }
    }

    /// The tick just handled held a frame: the clock up to the timeline's
    /// reach is in the file.
    pub(super) fn recorded(&mut self, timeline: &RecordTimeline) {
        if let Some(origin) = timeline.origin() {
            self.fill.recorded(origin, timeline.reach());
        }
    }

    /// The tick just handled passed in a pause.
    pub(super) fn paused(&mut self, timeline: &RecordTimeline) {
        self.fill.paused(timeline.reach());
    }

    /// A new frame laid at the clock time `tick` was taken at `taken`, `age`
    /// old.
    pub(super) fn frame_shown(&mut self, tick: i64, taken: Duration, age: i64) {
        self.lag.on_frame(tick, clock_units(taken), age);
        self.fill.delay(self.lag.lag());
    }

    /// Take what the capture sent and write what has its place by `now`.
    pub(super) fn write<Engine: RecordingEngine>(
        &mut self,
        engine: &mut Engine,
        now: Duration,
        controls: &RecordingControls,
    ) -> Result<(), RecordingFailure> {
        let muted = controls.mute_sound.load(Ordering::SeqCst);
        if muted != self.muted {
            self.muted = muted;
            self.fill.mute(clock_units(now), muted);
        }
        self.drain();
        match self.fill.take(clock_units(now)) {
            Some(block) => engine.write_sound(block.time, block.length, &block.samples),
            None => Ok(()),
        }
    }

    /// Raise the capture's stop, then write what came up to the video's end;
    /// the capture's thread is handed back unjoined.
    pub(super) fn close<Engine: RecordingEngine>(mut self, engine: &mut Engine) -> SoundEnd {
        self.feed.worker.iter().for_each(SoundWorker::raise);
        self.drain();
        let written = match self.fill.finish() {
            Some(block) => engine.write_sound(block.time, block.length, &block.samples),
            None => Ok(()),
        };
        SoundEnd { written, ..self.abandon() }
    }

    /// Raise the capture's stop and write nothing more, after a fault.
    pub(super) fn abandon(mut self) -> SoundEnd {
        self.feed.worker.iter().for_each(SoundWorker::raise);
        SoundEnd { written: Ok(()), opened: self.feed.opened.load(Ordering::SeqCst), thread: self.feed.worker.take() }
    }

    fn drain(&mut self) {
        while let Ok(packet) = self.feed.packets.try_recv() {
            self.fill.push(packet);
        }
    }
}
