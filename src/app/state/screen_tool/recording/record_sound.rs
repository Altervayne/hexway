//! The sound side of a recording's run, on the recording thread. Each
//! source asked for, the system's sound and the microphone, has its own
//! capture, whose packets come by channel, and its own `AudioFill`, so each
//! device's clock is followed apart. Each tick takes the packets, tells
//! every fill what the video's timeline now holds or passed in a pause, how
//! far the video's frames trail their ticks, and when its source's mute
//! changed, then mixes what every fill has laid (`AudioMix`) and writes it
//! as the file's one track. A muted source stays and records silence. At
//! the end every capture's stop is raised without waiting, what has come is
//! written up to the video's end, and the captures' threads are let go only
//! once the file is finished, so a capture stuck in Windows never holds the
//! file.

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
use crate::screen_tools::{AudioFill, AudioMix, FrameLag, RecordTimeline, SoundBlock, SoundPacket, Track, Tracks, clock_units};

/// The packets of one source's capture, and the thread making them. A
/// capture whose thread could not start has none: its source is silence.
pub(super) struct SoundFeed {
    pub(super) packets: Receiver<SoundPacket>,
    pub(super) worker: Option<SoundWorker>,
    /// Set once the capture has opened.
    pub(super) opened: Arc<AtomicBool>,
}

/// How a run's sound ended.
pub(super) struct SoundEnd {
    pub(super) written: Result<(), RecordingFailure>,
    /// The sources whose capture never opened: none of their sound is in
    /// the file.
    pub(super) lost: Tracks,
    /// The captures' threads, their stops raised, to let go once the file
    /// is finished.
    pub(super) threads: Vec<SoundWorker>,
}

/// One source of the track: its feed, laid on the video's time apart.
struct Source {
    track: Track,
    feed: SoundFeed,
    fill: AudioFill,
    muted: bool,
}

impl Source {
    fn drain(&mut self) {
        while let Ok(packet) = self.feed.packets.try_recv() {
            self.fill.push(packet);
        }
    }
}

/// A run's sound track, from its sources' feeds to the file.
pub(super) struct SoundRun {
    sources: Vec<Source>,
    mix: AudioMix,
    lag: FrameLag,
}

impl SoundRun {
    /// The track of `feeds`, each the capture of its source.
    pub(super) fn new(feeds: Vec<(Track, SoundFeed)>) -> SoundRun {
        let mix = AudioMix::new(feeds.len());
        let sources = feeds.into_iter().map(|(track, feed)| Source { track, feed, fill: AudioFill::new(), muted: false });
        SoundRun { sources: sources.collect(), mix, lag: FrameLag::default() }
    }

    /// The tick just handled held a frame: the clock up to the timeline's
    /// reach is in the file.
    pub(super) fn recorded(&mut self, timeline: &RecordTimeline) {
        if let Some(origin) = timeline.origin() {
            self.sources.iter_mut().for_each(|source| source.fill.recorded(origin, timeline.reach()));
        }
    }

    /// The tick just handled passed in a pause.
    pub(super) fn paused(&mut self, timeline: &RecordTimeline) {
        self.sources.iter_mut().for_each(|source| source.fill.paused(timeline.reach()));
    }

    /// A new frame laid at the clock time `tick` was taken at `taken`, `age`
    /// old.
    pub(super) fn frame_shown(&mut self, tick: i64, taken: Duration, age: i64) {
        self.lag.on_frame(tick, clock_units(taken), age);
        let lag = self.lag.lag();
        self.sources.iter_mut().for_each(|source| source.fill.delay(lag));
    }

    /// Take what the captures sent and write what has its place in every
    /// source by `now`.
    pub(super) fn write<Engine: RecordingEngine>(
        &mut self,
        engine: &mut Engine,
        now: Duration,
        controls: &RecordingControls,
    ) -> Result<(), RecordingFailure> {
        let clock = clock_units(now);
        for (index, source) in self.sources.iter_mut().enumerate() {
            let muted = controls.mute(source.track).load(Ordering::SeqCst);
            if muted != source.muted {
                source.muted = muted;
                source.fill.mute(clock, muted);
            }
            source.drain();
            if let Some(block) = source.fill.take(clock) {
                self.mix.add(index, block);
            }
        }
        write_block(engine, self.mix.take())
    }

    /// Raise every capture's stop, then write what came up to the video's
    /// end; the captures' threads are handed back unjoined.
    pub(super) fn close<Engine: RecordingEngine>(mut self, engine: &mut Engine) -> SoundEnd {
        self.raise();
        for (index, source) in self.sources.iter_mut().enumerate() {
            source.drain();
            if let Some(block) = source.fill.finish() {
                self.mix.add(index, block);
            }
        }
        let written = write_block(engine, self.mix.finish());
        SoundEnd { written, ..self.abandon() }
    }

    /// Raise every capture's stop and write nothing more, after a fault.
    pub(super) fn abandon(self) -> SoundEnd {
        self.raise();
        let mut lost = Tracks::default();
        let mut threads = Vec::new();
        for source in self.sources {
            if !source.feed.opened.load(Ordering::SeqCst) {
                *lost.of(source.track) = true;
            }
            threads.extend(source.feed.worker);
        }
        SoundEnd { written: Ok(()), lost, threads }
    }

    fn raise(&self) {
        self.sources.iter().filter_map(|source| source.feed.worker.as_ref()).for_each(SoundWorker::raise);
    }
}

/// Write `block` as the file's sound, when there is one.
fn write_block<Engine: RecordingEngine>(engine: &mut Engine, block: Option<SoundBlock>) -> Result<(), RecordingFailure> {
    match block {
        Some(block) => engine.write_sound(block.time, block.length, &block.samples),
        None => Ok(()),
    }
}
