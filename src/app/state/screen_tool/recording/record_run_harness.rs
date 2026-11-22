//! A stand-in recording thread for the run's tests: a host on a virtual
//! clock that advances to each tick it is asked to wait for (`fake_host`),
//! and the stand-in recorder it opens (`fake_engine`), which plays the host's
//! script of what each tick finds. Both note what they were asked. With a
//! stop to watch, the host also sleeps a moment per tick, so a worker thread
//! runs on it at a real pace; with controls to set, it pauses and discards at
//! the waits its stage names, as the person's clicks would.

// Submodules.
mod fake_host;

// -- Std Imports --
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

// -- Crate Imports --
use super::record_run::run_recording;
use super::{RecordTo, RecordingControls, RecordingOutcome, RecordingRequest};
use crate::platform::{EncoderProbe, RecordingFailure, RecordingStop, ScreenRectangle};
use crate::screen_tools::{Tracks, VirtualRect};

pub(super) use fake_host::FakeHost;

pub(super) const STEM: &str = "Screen Recording 2026-11-04 145203";
pub(super) const GIGABYTE: u64 = 1 << 30;
const SCREEN: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };
/// One tick of the timeline, rounded up.
pub(super) const TICK: Duration = Duration::from_nanos(33_333_334);

/// What the stand-in finds at one tick.
#[derive(Clone, Copy)]
pub(super) enum Tick {
    New,
    Same,
    Changed,
    /// The capture's item closed: the screen is gone.
    Gone,
    /// A new frame, and the write at this tick holds the thread this many
    /// ticks.
    SlowNew(u32),
    /// A new frame, and the next write fails.
    WriteFails(RecordingFailure),
    FrameFails(RecordingFailure),
}

/// What a stand-in run is set up with.
pub(super) struct Stage {
    pub(super) folder: Option<PathBuf>,
    pub(super) free_at_start: Option<u64>,
    pub(super) free_running: Option<u64>,
    /// The screen is gone when the run looks for it.
    pub(super) screen_gone: bool,
    pub(super) probe: Result<EncoderProbe, RecordingFailure>,
    pub(super) open_fails: Option<RecordingFailure>,
    /// Opens that find their name taken after the look, as a race would.
    pub(super) races: u32,
    ticks: VecDeque<Tick>,
    /// New frames forever once the ticks run out, until the stop.
    pub(super) endless: bool,
    /// The wait, counted from 1, that fails, and how.
    pub(super) clock_fails_at: Option<(u32, RecordingFailure)>,
    pub(super) finish_fails: Option<RecordingFailure>,
    /// Once finished, the partial is opened without sharing and held by the
    /// host, as another program could.
    pub(super) hold_partial: bool,
    pub(super) stop: Option<RecordingStop>,
    /// The controls the person's clicks set, at the waits below.
    pub(super) controls: Option<Arc<RecordingControls>>,
    /// The waits, counted from 1, from which and until which it is paused.
    pub(super) paused_waits: Option<(u32, u32)>,
    /// The wait, counted from 1, at which the person discards it.
    pub(super) discard_at: Option<u32>,
}

/// A run in `folder` with room, both encoders, and `ticks` then a stop.
pub(super) fn stage(folder: &Path, ticks: &[Tick]) -> Stage {
    Stage {
        folder: Some(folder.to_path_buf()),
        free_at_start: Some(100 * GIGABYTE),
        free_running: Some(100 * GIGABYTE),
        screen_gone: false,
        probe: Ok(EncoderProbe { hardware: true, software: true }),
        open_fails: None,
        races: 0,
        ticks: ticks.iter().copied().collect(),
        endless: false,
        clock_fails_at: None,
        finish_fails: None,
        hold_partial: false,
        stop: None,
        controls: None,
        paused_waits: None,
        discard_at: None,
    }
}

/// The file names in `folder`, sorted.
pub(super) fn names(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).expect("the folder");
    let mut found: Vec<String> = entries.map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned()).collect();
    found.sort();
    found
}

/// A whole-screen recording on a 1920 x 1080 screen into `folder`.
pub(super) fn request(folder: &Path) -> RecordingRequest {
    RecordingRequest {
        screen: SCREEN,
        area: VirtualRect { left: 0, top: 0, right: 1920, bottom: 1080 },
        border: 3,
        pointer: true,
        clicks: None,
        tracks: Tracks::default(),
        save_to: RecordTo::Chosen(folder.to_path_buf()),
        stem: STEM.to_owned(),
    }
}

/// Run `request` on `host` to its end and give every outcome.
pub(super) fn run(host: &mut FakeHost, request: &RecordingRequest) -> Vec<RecordingOutcome> {
    run_with(host, request, &RecordingControls::default()).into_iter().map(|(outcome, _)| outcome).collect()
}

/// Run `request` on `host` with `controls` to its end and give every
/// outcome with the host's clock when it came.
pub(super) fn run_with(host: &mut FakeHost, request: &RecordingRequest, controls: &RecordingControls) -> Vec<(RecordingOutcome, Duration)> {
    let (clock, mut outcomes) = (Rc::clone(&host.clock), Vec::new());
    run_recording(request, host, controls, &mut |outcome| outcomes.push((outcome, clock.get())));
    outcomes
}
