//! A run's sound track driven tick by tick on its own, as the recording
//! thread drives it: the video's frame lag moves every source alike; sound
//! that arrives after the last tick is still written when the track closes;
//! and the sound waits for the lag to be read, then keeps one delay, so its
//! start holds no silence, cut or repeated frame (`start_tests`).

// Submodules.
mod start_tests;

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Sender, channel};

// -- Crate Imports --
use super::RecordingControls;
use super::record_run::RecordingEngine;
use super::record_sound::{SoundFeed, SoundRun};
use crate::platform::{FrameNews, RecordingFailure, RingMark};
use crate::screen_tools::{RecordTimeline, SoundPacket, Track};

/// The clock's 10 ms in 100-nanosecond units, and its frames.
const TEN_MS: i64 = 100_000;
const TEN_MS_FRAMES: usize = 480;

/// A recorder that keeps only the sound written, left samples end to end.
#[derive(Default)]
struct SoundOnly {
    left: Vec<i16>,
    reached: i64,
}

impl RecordingEngine for SoundOnly {
    fn take_newest_frame(&mut self) -> Result<FrameNews, RecordingFailure> {
        Ok(FrameNews::New)
    }

    fn hold_frame(&mut self, _time: i64, _marks: &[RingMark]) -> Result<(), RecordingFailure> {
        Ok(())
    }

    fn write_held(&mut self, _length: i64) -> Result<(), RecordingFailure> {
        Ok(())
    }

    fn frame_age(&self) -> Option<i64> {
        None
    }

    fn has_sound(&self) -> bool {
        true
    }

    fn draws_rings(&self) -> bool {
        false
    }

    fn write_sound(&mut self, time: i64, length: i64, samples: &[i16]) -> Result<(), RecordingFailure> {
        assert_eq!(time, self.reached, "each block starts where the last ended");
        self.reached += length;
        self.left.extend(samples.iter().step_by(2));
        Ok(())
    }

    fn finish(self) -> Result<(), RecordingFailure> {
        Ok(())
    }
}

/// A feed whose packets the test sends.
fn feed() -> (Sender<SoundPacket>, SoundFeed) {
    let (sender, packets) = channel();
    (sender, SoundFeed { packets, worker: None, opened: Arc::new(AtomicBool::new(true)) })
}

/// 10 ms heard at `at`, every sample `value`.
fn packet(at: i64, value: i16) -> SoundPacket {
    SoundPacket { at, samples: vec![value; TEN_MS_FRAMES * 2] }
}

/// Drive `sound` for `ticks` ticks, each bringing a frame `age` old when
/// taken, as the recording thread does; the clock time of the first frame.
fn run_ticks(sound: &mut SoundRun, engine: &mut SoundOnly, ticks: u32, age: i64) -> i64 {
    let (mut timeline, controls) = (RecordTimeline::new(), RecordingControls::default());
    for _ in 0..ticks {
        let now = timeline.next_due();
        let sample = timeline.on_tick(now, true).expect("a frame each tick");
        sound.recorded(&timeline);
        let origin = timeline.origin().expect("started");
        sound.frame_shown(origin + sample.time, now, age);
        sound.write(engine, now, &controls).expect("written");
    }
    timeline.origin().expect("started")
}

#[test]
fn the_video_s_frame_lag_moves_every_source_alike() {
    // Every frame 40 ms old: the lag read, and the delay of both sources.
    const AGE: i64 = 400_000;
    let ((system_sender, system), (microphone_sender, microphone)) = (feed(), feed());
    // The loopback sends only its click; the microphone sends all the time,
    // its click at the same moment.
    system_sender.send(packet(50 * TEN_MS, 100)).expect("the feed is open");
    for index in 0..100 {
        microphone_sender.send(packet(index * TEN_MS, if index == 50 { 1000 } else { 0 })).expect("the feed is open");
    }
    let mut sound = SoundRun::new(vec![(Track::SystemSound, system), (Track::Microphone, microphone)]);
    let mut engine = SoundOnly::default();
    let origin = run_ticks(&mut sound, &mut engine, 30, AGE);
    let _ = sound.close(&mut engine);
    let heard: Vec<usize> = (0..engine.left.len()).filter(|index| engine.left[*index] != 0).collect();
    assert_eq!(heard.len(), TEN_MS_FRAMES, "one click, not one per source");
    assert!(heard.iter().all(|index| engine.left[*index] == 1100), "summed on the same frames");
    let expected = ((50 * TEN_MS + AGE - origin) * 48_000 / 10_000_000) as usize;
    assert!(heard[0].abs_diff(expected) <= 1, "laid at frame {}, 40 ms after it was heard: {expected}", heard[0]);
}

#[test]
fn sound_that_comes_after_the_last_tick_is_written_when_the_track_closes() {
    let (sender, microphone) = feed();
    for index in 0..60 {
        sender.send(packet(index * TEN_MS, 7)).expect("the feed is open");
    }
    let mut sound = SoundRun::new(vec![(Track::Microphone, microphone)]);
    let mut engine = SoundOnly::default();
    run_ticks(&mut sound, &mut engine, 30, 0);
    // The rest arrives between the last tick and the stop.
    for index in 60..120 {
        sender.send(packet(index * TEN_MS, 7)).expect("the feed is open");
    }
    let _ = sound.close(&mut engine);
    assert!(engine.left.len() >= 47_000, "about a second of video: {}", engine.left.len());
    assert!(engine.left.iter().all(|sample| *sample == 7), "no silence where the late sound belongs");
}
