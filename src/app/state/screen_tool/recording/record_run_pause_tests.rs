//! A recording's run under the person's controls, on the stand-in
//! recording thread: it is said to have started only once its first frame
//! is in, however late that comes; a pause writes nothing and leaves no gap
//! in the file's time; a discard removes the file it was writing and no
//! other, and one it cannot remove is said to be kept; and the partial's
//! size is read back while it records.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

// -- Crate Imports --
use super::record_run_harness::{FakeHost, STEM, Tick, names, request, run_with, stage};
use super::{RecordingCause, RecordingControls, RecordingOutcome};
use crate::config::scratch::ScratchDirectory;

/// One tick of the timeline in 100-nanosecond units, rounded down.
const TICK_UNITS: i64 = 333_333;

#[test]
fn the_run_is_said_to_have_started_only_when_its_first_frame_is_in() {
    let scratch = ScratchDirectory::new("record_run_late_start");
    let ticks = [Tick::Same, Tick::Same, Tick::Same, Tick::New, Tick::New];
    let mut host = FakeHost::new(stage(&scratch.path, &ticks));
    let outcomes = run_with(&mut host, &request(&scratch.path), &RecordingControls::default());
    let (started, at) = &outcomes[0];
    assert!(matches!(started, RecordingOutcome::Started { .. }), "{outcomes:?}");
    assert_eq!(*at, Duration::from_millis(100), "the fourth tick brought the first frame");
    assert!(matches!(outcomes[1].0, RecordingOutcome::Finished(_)));
}

#[test]
fn a_pause_writes_nothing_and_the_file_s_time_runs_on_without_a_gap() {
    let scratch = ScratchDirectory::new("record_run_pause");
    let controls = Arc::new(RecordingControls::default());
    let mut set = stage(&scratch.path, &[Tick::New; 10]);
    (set.controls, set.paused_waits) = (Some(Arc::clone(&controls)), Some((3, 6)));
    let mut host = FakeHost::new(set);
    let outcomes = run_with(&mut host, &request(&scratch.path), &controls);
    let Some((RecordingOutcome::Finished(file), _)) = outcomes.last() else { panic!("not finished: {outcomes:?}") };
    let times: Vec<i64> = host.written.borrow().iter().map(|(time, _)| *time).collect();
    let expected: Vec<i64> = (0..7).map(|index| index * TICK_UNITS + index / 3).collect();
    assert_eq!(times, expected, "seven of ten ticks written, one after another");
    assert_eq!(file.length, Duration::from_nanos(233_333_334), "the three paused ticks are left out");
}

#[test]
fn a_discard_removes_the_file_it_was_writing() {
    let scratch = ScratchDirectory::new("record_run_discard");
    let controls = Arc::new(RecordingControls::default());
    let mut set = stage(&scratch.path, &[Tick::New; 5]);
    (set.controls, set.discard_at) = (Some(Arc::clone(&controls)), Some(3));
    let outcomes = run_with(&mut FakeHost::new(set), &request(&scratch.path), &controls);
    let said: Vec<&RecordingOutcome> = outcomes.iter().map(|(outcome, _)| outcome).collect();
    assert!(matches!(said.as_slice(), [RecordingOutcome::Started { .. }, RecordingOutcome::Discarded]), "{said:?}");
    assert!(names(&scratch.path).is_empty(), "no partial and no real file is left");
}

#[test]
fn a_discard_removes_only_its_own_partial_and_leaves_a_finished_video_and_a_stale_partial() {
    let scratch = ScratchDirectory::new("record_run_discard_siblings");
    scratch.write(&format!("{STEM}.mp4"), b"kept");
    scratch.write(&format!("{STEM}.hexsnap-recording"), b"a crash's");
    let controls = Arc::new(RecordingControls::default());
    let mut set = stage(&scratch.path, &[Tick::New; 5]);
    (set.controls, set.discard_at) = (Some(Arc::clone(&controls)), Some(3));
    let outcomes = run_with(&mut FakeHost::new(set), &request(&scratch.path), &controls);
    assert!(matches!(outcomes.last(), Some((RecordingOutcome::Discarded, _))), "{outcomes:?}");
    assert_eq!(names(&scratch.path), [format!("{STEM}.hexsnap-recording"), format!("{STEM}.mp4")]);
    assert_eq!(std::fs::read(scratch.path.join(format!("{STEM}.mp4"))).unwrap(), b"kept");
    assert_eq!(std::fs::read(scratch.path.join(format!("{STEM}.hexsnap-recording"))).unwrap(), b"a crash's");
}

#[test]
fn a_discard_that_cannot_remove_its_file_says_it_is_kept_never_discarded() {
    let scratch = ScratchDirectory::new("record_run_discard_held");
    let controls = Arc::new(RecordingControls::default());
    let mut set = stage(&scratch.path, &[Tick::New; 5]);
    (set.controls, set.discard_at, set.hold_partial) = (Some(Arc::clone(&controls)), Some(3), true);
    let mut host = FakeHost::new(set);
    let outcomes = run_with(&mut host, &request(&scratch.path), &controls);
    let partial = scratch.path.join(format!("{STEM}.hexsnap-recording"));
    let Some((RecordingOutcome::Failed { cause: RecordingCause::NotRemoved(_), kept: Some(kept) }, _)) = outcomes.last() else {
        panic!("not kept: {outcomes:?}")
    };
    assert_eq!(kept, &partial);
    assert!(scratch.path.join(format!("{STEM}.hexsnap-discarded")).exists(), "held open: marked beside it");
    drop(host);
    assert!(partial.exists(), "never said gone while it is there");
    assert!(super::recovery::recover_partials(&scratch.path).is_empty(), "a marked partial never comes back as a video");
    assert!(!partial.exists(), "released, the next start removes it quietly");
}

#[test]
fn the_partial_s_size_is_read_back_every_second() {
    let scratch = ScratchDirectory::new("record_run_size");
    let controls = RecordingControls::default();
    let mut host = FakeHost::new(stage(&scratch.path, &[Tick::New; 40]));
    run_with(&mut host, &request(&scratch.path), &controls);
    let bytes = controls.bytes.load(Ordering::Relaxed);
    assert!(bytes > 0 && bytes % 5 == 0, "the stand-in writes five bytes a sample: {bytes}");
}
