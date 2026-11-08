//! The microphone beside the system's sound on the stand-in recording
//! thread: both mixed into the file's one track, or either alone with no
//! capture started for the other; each muted on its own while its track
//! stays; a microphone that goes silent mid-run, or never opens, leaves
//! silence, the system's sound still whole; and a file refusing a sound
//! stream loses both.

// -- Std Imports --
use std::sync::atomic::Ordering;

// -- Crate Imports --
use super::record_run_harness::{FakeHost, Tick, request, run_with, stage};
use super::record_sound_tests::{video_length, written_sound};
use super::{RecordingControls, RecordingOutcome, RecordingRequest};
use crate::config::scratch::ScratchDirectory;
use crate::screen_tools::{SoundPacket, Tracks};

/// The clock's 10 ms in 100-nanosecond units, and its frames.
const TEN_MS: i64 = 100_000;
const TEN_MS_FRAMES: usize = 480;
/// What each source plays, sample for sample.
const SYSTEM: i16 = 100;
const VOICE: i16 = 20;
const BOTH: Tracks = Tracks { microphone: true, system_sound: true };
const MICROPHONE_ONLY: Tracks = Tracks { microphone: true, system_sound: false };
const SYSTEM_ONLY: Tracks = Tracks { microphone: false, system_sound: true };

/// `packets` packets of 10 ms of `value` from the clock's start.
fn playing(value: i16, packets: i64) -> Vec<SoundPacket> {
    (0..packets).map(|index| SoundPacket { at: index * TEN_MS, samples: vec![value; TEN_MS_FRAMES * 2] }).collect()
}

/// A second of video with both sources playing 1.5 s.
fn host(folder: &std::path::Path) -> FakeHost {
    let mut host = FakeHost::new(stage(folder, &[Tick::New; 30]));
    (host.sound, host.microphone) = (playing(SYSTEM, 150), playing(VOICE, 150));
    host
}

fn asking(tracks: Tracks, folder: &std::path::Path) -> RecordingRequest {
    RecordingRequest { tracks, ..request(folder) }
}

/// Run `tracks` on `host` with `controls`: the left samples written, after
/// checking the track is as long as the video, and what was lost.
fn recorded(host: &mut FakeHost, tracks: Tracks, controls: &RecordingControls) -> (Vec<i16>, Tracks) {
    let folder = host.stage.folder.clone().expect("a folder");
    let outcomes = run_with(host, &asking(tracks, &folder), controls);
    assert_eq!(outcomes[0].0, RecordingOutcome::Started { software: false, sound: true });
    let (left, length) = written_sound(host);
    assert_eq!(length, video_length(&outcomes), "{tracks:?}: as long as the video");
    let Some((RecordingOutcome::Finished(file), _)) = outcomes.last() else { panic!("not finished: {outcomes:?}") };
    (left, file.sound_lost)
}

#[test]
fn the_microphone_and_the_system_s_sound_are_mixed_into_the_file_s_one_track() {
    let scratch = ScratchDirectory::new("record_microphone_both");
    let mut both = host(&scratch.path);
    let (left, lost) = recorded(&mut both, BOTH, &RecordingControls::default());
    assert_eq!((both.sound_starts, lost), (2, Tracks::default()), "a capture per source, both recorded");
    assert!(both.opened[0].sound, "one sound stream in the file");
    assert_eq!(left.len(), 48_000, "a second of frames");
    assert!(left.iter().all(|sample| *sample == SYSTEM + VOICE), "summed frame for frame");
}

#[test]
fn either_source_alone_records_only_itself_and_starts_no_capture_for_the_other() {
    for (tracks, heard) in [(MICROPHONE_ONLY, VOICE), (SYSTEM_ONLY, SYSTEM)] {
        let scratch = ScratchDirectory::new("record_microphone_alone");
        let mut alone = host(&scratch.path);
        let (left, lost) = recorded(&mut alone, tracks, &RecordingControls::default());
        assert_eq!((alone.sound_starts, lost), (1, Tracks::default()), "{tracks:?}");
        assert!(left.iter().all(|sample| *sample == heard), "{tracks:?}: only its own source");
        let other = if tracks.microphone { &alone.sound } else { &alone.microphone };
        assert_eq!(other.len(), 150, "{tracks:?}: the other source's capture never started");
    }
}

#[test]
fn each_source_is_muted_on_its_own_and_the_track_stays() {
    for (microphone_muted, heard) in [(true, SYSTEM), (false, VOICE)] {
        let scratch = ScratchDirectory::new("record_microphone_mute");
        let controls = RecordingControls::default();
        controls.mute_microphone.store(microphone_muted, Ordering::SeqCst);
        controls.mute_sound.store(!microphone_muted, Ordering::SeqCst);
        let (left, _) = recorded(&mut host(&scratch.path), BOTH, &controls);
        assert!(left.iter().all(|sample| *sample == heard), "microphone muted {microphone_muted}: the other source alone");
    }
    let scratch = ScratchDirectory::new("record_microphone_mute_both");
    let controls = RecordingControls::default();
    controls.mute_microphone.store(true, Ordering::SeqCst);
    controls.mute_sound.store(true, Ordering::SeqCst);
    let (left, _) = recorded(&mut host(&scratch.path), BOTH, &controls);
    assert!(left.len() == 48_000 && left.iter().all(|sample| *sample == 0), "both muted: silence, the track kept");
}

#[test]
fn a_microphone_that_goes_silent_mid_run_leaves_silence_after_and_the_system_s_sound_whole() {
    let scratch = ScratchDirectory::new("record_microphone_stops");
    let mut stops = FakeHost::new(stage(&scratch.path, &[Tick::New; 45]));
    (stops.sound, stops.microphone) = (playing(SYSTEM, 200), playing(VOICE, 50));
    let (left, lost) = recorded(&mut stops, BOTH, &RecordingControls::default());
    assert_eq!((left.len(), lost), (72_000, Tracks::default()), "a second and a half, both recorded");
    assert!(left[..24_000].iter().all(|sample| *sample == SYSTEM + VOICE), "both for the first half second");
    assert!(left[24_000..].iter().all(|sample| *sample == SYSTEM), "then the system's sound alone, no gap");
}

#[test]
fn a_microphone_that_never_opens_leaves_silence_and_is_said_while_the_system_s_sound_is_recorded() {
    let scratch = ScratchDirectory::new("record_microphone_shut");
    let mut shut = host(&scratch.path);
    shut.microphone_shut = true;
    shut.microphone.clear();
    let (left, lost) = recorded(&mut shut, BOTH, &RecordingControls::default());
    assert_eq!(lost, MICROPHONE_ONLY, "the chip says the microphone was not recorded");
    assert!(left.iter().all(|sample| *sample == SYSTEM), "the system's sound alone");
    let mut alone = host(&scratch.path);
    (alone.microphone_shut, alone.microphone) = (true, Vec::new());
    let (left, lost) = recorded(&mut alone, MICROPHONE_ONLY, &RecordingControls::default());
    assert_eq!(lost, MICROPHONE_ONLY);
    assert!(left.iter().all(|sample| *sample == 0), "a silent track as long as the video");
}

#[test]
fn a_refused_sound_stream_loses_both_sources_and_records_the_video_alone() {
    let scratch = ScratchDirectory::new("record_microphone_refused");
    let mut refused = host(&scratch.path);
    refused.stream_refused = true;
    let outcomes = run_with(&mut refused, &asking(BOTH, &scratch.path), &RecordingControls::default());
    assert_eq!(outcomes[0].0, RecordingOutcome::Started { software: false, sound: false });
    let Some((RecordingOutcome::Finished(file), _)) = outcomes.last() else { panic!("not finished: {outcomes:?}") };
    assert_eq!((file.sound_lost, refused.sound_starts), (BOTH, 0), "no capture for a file without a sound stream");
}
