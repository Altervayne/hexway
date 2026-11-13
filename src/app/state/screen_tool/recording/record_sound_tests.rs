//! A recording's sound on the stand-in recording thread: the track starts
//! with the sound heard at the first frame and keeps each frame's time
//! against the video's timeline; a pause leaves the same stretch out of both
//! tracks; muted or silent, the track is silence as long as the video; a
//! sound stream refused or a capture that never opens is said; a capture
//! stuck in its open never holds the file; and a recording without sound
//! starts no capture at all.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

// -- Crate Imports --
use super::audio_worker::{SoundSource, SoundSystem, SoundWorker};
use super::record_run::run_recording;
use super::record_run_harness::{FakeHost, Tick, request, run_with, stage};
use super::record_sound::SoundFeed;
use super::{RecordingControls, RecordingOutcome, RecordingRequest};
use crate::config::scratch::ScratchDirectory;
use crate::platform::{CapturedSound, RecordingStop, SoundDevice, SoundFailure};
use crate::screen_tools::{SoundPacket, Tracks};

/// The clock's 10 ms in 100-nanosecond units, and its frames.
const TEN_MS: i64 = 100_000;
const TEN_MS_FRAMES: usize = 480;

/// `count` packets of 10 ms heard from the clock's start, each frame's
/// samples its number on the clock.
fn heard(count: usize) -> Vec<SoundPacket> {
    (0..count)
        .map(|index| SoundPacket {
            at: index as i64 * TEN_MS,
            samples: (0..TEN_MS_FRAMES).flat_map(|frame| [(index * TEN_MS_FRAMES + frame) as i16; 2]).collect(),
        })
        .collect()
}

fn sound_request(folder: &std::path::Path) -> RecordingRequest {
    RecordingRequest { tracks: Tracks { microphone: false, system_sound: true }, ..request(folder) }
}

/// The left samples the run wrote, checking its blocks run on from the
/// file's start, and their length in 100-nanosecond units.
pub(super) fn written_sound(host: &FakeHost) -> (Vec<i16>, i64) {
    let sounds = host.sounds.borrow();
    let mut reached = 0;
    for (time, length, _) in sounds.iter() {
        assert_eq!(*time, reached, "each block starts where the last ended, the first at 0");
        reached += length;
    }
    (sounds.iter().flat_map(|(_, _, samples)| samples.iter().step_by(2).copied()).collect(), reached)
}

/// The finished file's length, in 100-nanosecond units.
pub(super) fn video_length(outcomes: &[(RecordingOutcome, Duration)]) -> i64 {
    let Some((RecordingOutcome::Finished(file), _)) = outcomes.last() else { panic!("not finished: {outcomes:?}") };
    (file.length.as_nanos() / 100) as i64
}

#[test]
fn the_sound_starts_at_the_first_frame_and_keeps_its_time_against_the_video_s() {
    let scratch = ScratchDirectory::new("record_sound_stamps");
    let mut ticks = vec![Tick::Same; 3];
    ticks.extend([Tick::New; 15]);
    let mut host = FakeHost::new(stage(&scratch.path, &ticks));
    host.sound = heard(60);
    let outcomes = run_with(&mut host, &sound_request(&scratch.path), &RecordingControls::default());
    assert_eq!(host.sound_starts, 1);
    let (left, length) = written_sound(&host);
    assert_eq!(length, video_length(&outcomes), "as long as the video");
    let expected: Vec<i16> = (4800..28_800).collect();
    assert_eq!(left, expected, "frame 0 is the sound heard at the first frame's tick, 100 ms in");
}

#[test]
fn a_pause_leaves_the_same_stretch_out_of_the_sound_and_the_video() {
    let scratch = ScratchDirectory::new("record_sound_pause");
    let controls = Arc::new(RecordingControls::default());
    let mut set = stage(&scratch.path, &[Tick::New; 10]);
    (set.controls, set.paused_waits) = (Some(Arc::clone(&controls)), Some((3, 6)));
    let mut host = FakeHost::new(set);
    host.sound = heard(40);
    let outcomes = run_with(&mut host, &sound_request(&scratch.path), &controls);
    assert_eq!(host.written.borrow().len(), 7, "three of ten ticks paused");
    let (left, length) = written_sound(&host);
    assert_eq!(length, video_length(&outcomes), "as long as the video");
    let expected: Vec<i16> = (0..3200).chain(8000..16_000).collect();
    assert_eq!(left, expected, "the 100 paused ms, 4800 frames, are left out of the sound too");
}

#[test]
fn muted_or_with_nothing_heard_the_track_is_silence_as_long_as_the_video() {
    for muted in [true, false] {
        let scratch = ScratchDirectory::new("record_sound_silence");
        let controls = RecordingControls::default();
        controls.mute_sound.store(muted, Ordering::SeqCst);
        let mut host = FakeHost::new(stage(&scratch.path, &[Tick::New; 30]));
        host.sound = if muted { heard(100) } else { Vec::new() };
        let outcomes = run_with(&mut host, &sound_request(&scratch.path), &controls);
        let (left, length) = written_sound(&host);
        assert_eq!(length, video_length(&outcomes), "muted {muted}");
        assert_eq!(left.len(), 48_000, "a second of frames");
        assert!(left.iter().all(|sample| *sample == 0), "muted {muted}");
    }
}

#[test]
fn a_refused_sound_stream_says_so_at_the_start_and_the_end_and_records_the_video_alone() {
    let scratch = ScratchDirectory::new("record_sound_refused");
    let mut host = FakeHost::new(stage(&scratch.path, &[Tick::New; 10]));
    host.stream_refused = true;
    let outcomes = run_with(&mut host, &sound_request(&scratch.path), &RecordingControls::default());
    assert_eq!(outcomes[0].0, RecordingOutcome::Started { software: false, sound: false });
    let Some((RecordingOutcome::Finished(file), _)) = outcomes.last() else { panic!("not finished: {outcomes:?}") };
    assert!(file.sound_lost.system_sound, "the chip says the sound was not recorded");
    assert_eq!(file.sound, Tracks::default(), "the history says it holds no sound");
    assert_eq!(host.sound_starts, 0, "no capture for a file without a sound stream");
}

#[test]
fn a_capture_that_never_opens_leaves_silence_and_says_the_sound_was_not_recorded() {
    let scratch = ScratchDirectory::new("record_sound_never_opened");
    let mut host = FakeHost::new(stage(&scratch.path, &[Tick::New; 10]));
    host.capture_shut = true;
    let outcomes = run_with(&mut host, &sound_request(&scratch.path), &RecordingControls::default());
    assert_eq!(outcomes[0].0, RecordingOutcome::Started { software: false, sound: true });
    let Some((RecordingOutcome::Finished(file), _)) = outcomes.last() else { panic!("not finished: {outcomes:?}") };
    assert!(file.sound_lost.system_sound);
    assert!(written_sound(&host).0.iter().all(|sample| *sample == 0), "a silent track as long as the video");
    let mut heard = FakeHost::new(stage(&scratch.path, &[Tick::New; 10]));
    let outcomes = run_with(&mut heard, &sound_request(&scratch.path), &RecordingControls::default());
    let held = Tracks { microphone: false, system_sound: true };
    let none_lost = |file: &super::RecordedFile| file.sound_lost == Tracks::default() && file.sound == held;
    assert!(matches!(outcomes.last(), Some((RecordingOutcome::Finished(file), _)) if none_lost(file)), "{outcomes:?}");
}

/// A capture Windows holds inside its open until the test lets it go.
struct StuckInOpen {
    stop: RecordingStop,
    entered: Sender<()>,
    release: Receiver<()>,
    /// Set once the open has returned.
    returned: Arc<AtomicBool>,
}

impl SoundSystem for StuckInOpen {
    type Source = NeverOpened;

    fn open(&mut self) -> Result<NeverOpened, SoundFailure> {
        let _ = self.entered.send(());
        // A hang guard only: the test lets it go long before.
        let _ = self.release.recv_timeout(Duration::from_secs(60));
        self.returned.store(true, Ordering::SeqCst);
        Err(SoundFailure { code: 0x8889_0004 })
    }

    fn sleep(&mut self, wait: Duration) -> bool {
        std::thread::sleep(wait);
        self.stop.is_raised()
    }

    fn now(&self) -> i64 {
        0
    }

    fn on_clock(&self, heard: i64) -> i64 {
        heard
    }
}

struct NeverOpened;

impl SoundSource for NeverOpened {
    fn read(&mut self, _into: &mut Vec<CapturedSound>) -> Result<(), SoundFailure> {
        Ok(())
    }

    fn still_default(&mut self) -> bool {
        true
    }
}

#[test]
fn a_capture_stuck_in_its_open_never_holds_the_file_s_finish() {
    let scratch = ScratchDirectory::new("record_sound_stuck");
    let ((entered_sender, entered), (release_sender, release)) = (channel(), channel());
    let (sender, packets) = channel();
    let (opened, returned) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let thread_returned = Arc::clone(&returned);
    let make = move |stop| Some(StuckInOpen { stop, entered: entered_sender, release, returned: thread_returned });
    let worker = SoundWorker::spawn(SoundDevice::SystemSound, (sender, Arc::clone(&opened)), make).expect("the thread starts");
    entered.recv_timeout(Duration::from_secs(60)).expect("the capture is inside its open");
    let mut host = FakeHost::new(stage(&scratch.path, &[Tick::New; 10]));
    host.feed = Some(SoundFeed { packets, worker: Some(worker), opened });
    let mut said = Vec::new();
    run_recording(&sound_request(&scratch.path), &mut host, &RecordingControls::default(), &mut |outcome| {
        // Each outcome notes whether the capture was still held when it was
        // said; the last one lets it go.
        let last = !matches!(outcome, RecordingOutcome::Started { .. });
        said.push((outcome, returned.load(Ordering::SeqCst)));
        if last {
            let _ = release_sender.send(());
        }
    });
    let Some((RecordingOutcome::Finished(file), open_returned)) = said.last() else { panic!("not finished: {said:?}") };
    assert!(!open_returned, "the file was finished and named while the capture was still stuck in its open");
    assert!(file.sound_lost.system_sound && file.path.exists());
}

#[test]
fn a_recording_without_sound_starts_no_capture_and_writes_no_sound() {
    let scratch = ScratchDirectory::new("record_sound_off");
    let mut host = FakeHost::new(stage(&scratch.path, &[Tick::New; 10]));
    host.sound = heard(40);
    let outcomes = run_with(&mut host, &request(&scratch.path), &RecordingControls::default());
    assert!(matches!(outcomes.last(), Some((RecordingOutcome::Finished(_), _))), "{outcomes:?}");
    assert_eq!(host.sound_starts, 0, "no capture thread");
    assert!(!host.opened[0].sound, "no sound stream in the file");
    assert!(host.sounds.borrow().is_empty());
}
