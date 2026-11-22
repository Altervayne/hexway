//! One recording, from its request to its last outcome, against what the
//! recording thread can do (`RecordingHost`) and the recorder it opens
//! (`RecordingEngine`), so the whole run is tested on stand-ins. The start
//! checks the folder, the room left and the area, probes the encoders and
//! opens the recorder on the first free partial name (`record_file`). Each
//! tick then takes the newest frame, writes the sample held before it with
//! its full length and holds the new one; the run is said to have started
//! once the first frame is held, never before. While paused, ticks pass with
//! nothing written. With sound, each tick also writes the sound of every
//! source that has found its place (`record_sound`). With click rings, the
//! clicks are heard from just before the first tick until the loop ends or
//! the rings cannot be drawn, and each held frame carries the rings alive at
//! its time (`record_clicks`). Every second the partial's size is read, and
//! every 5 seconds the room left is read and the screen
//! looked for. A stop, or a reason of its own, ends the run (`record_end`):
//! the last sample and the rest of the sound written, the file finished and
//! renamed to its first free real name; a discard closes it and removes it
//! instead. The start is in `opening` and a tick's work in `ticking`.

// Submodules.
mod opening;
mod ticking;

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

// -- Crate Imports --
use super::record_end::{close_sound, finish, write_last};
use super::record_file::remove_discarded_partial;
use super::audio_worker::SoundWorker;
use super::record_clicks::{ClickFeed, ClickRun, start_feed};
use super::record_sound::{SoundFeed, SoundRun};
use super::{RecordTo, RecordingControls, RecordingOutcome, RecordingRequest, StopReason};
use crate::platform::{ClockWake, EncoderProbe, FrameNews, RecordingFailure, RecordingSetup, RingMark, ScreenRectangle, SoundDevice};
use crate::screen_tools::{RecordTimeline, SpaceChecks, Tracks, keeps_recording};

use opening::start;
use ticking::advance;

pub(super) use ticking::write_held;

/// The recorder a run drives: the platform's, or a stand-in in tests.
pub(super) trait RecordingEngine {
    /// Take the newest frame when one came.
    fn take_newest_frame(&mut self) -> Result<FrameNews, RecordingFailure>;
    /// Hold the newest frame as the sample at `time`, in 100-nanosecond
    /// units, until its length is known, `marks` drawn over it.
    fn hold_frame(&mut self, time: i64, marks: &[RingMark]) -> Result<(), RecordingFailure>;
    /// Write the held sample lasting `length`, in 100-nanosecond units.
    fn write_held(&mut self, length: i64) -> Result<(), RecordingFailure>;
    /// How old the newest frame taken was when taken, in 100-nanosecond
    /// units, when known.
    fn frame_age(&self) -> Option<i64>;
    /// Whether the file has a sound stream.
    fn has_sound(&self) -> bool;
    /// Whether click rings are drawn.
    fn draws_rings(&self) -> bool;
    /// Write `samples`, left then right, as the sound at `time` lasting
    /// `length`, in 100-nanosecond units.
    fn write_sound(&mut self, time: i64, length: i64, samples: &[i16]) -> Result<(), RecordingFailure>;
    /// Finish and close the file.
    fn finish(self) -> Result<(), RecordingFailure>;
}

/// What the recording thread offers a run.
pub(super) trait RecordingHost {
    type Engine: RecordingEngine;
    /// The folder `place` names, made when it is the default one.
    fn folder(&mut self, place: &RecordTo) -> Option<PathBuf>;
    /// The room left on `folder`'s volume, when known.
    fn free_space(&mut self, folder: &Path) -> Option<u64>;
    /// Whether a screen is still attached at exactly the bounds `screen`.
    fn screen_present(&mut self, screen: ScreenRectangle) -> bool;
    fn probe(&mut self) -> Result<EncoderProbe, RecordingFailure>;
    /// Run the thread below normal priority.
    fn lower_priority(&mut self);
    /// Open the recorder; its partial file exists once this succeeds.
    fn open(&mut self, setup: &RecordingSetup) -> Result<Self::Engine, RecordingFailure>;
    /// Start capturing `device`, stamped on this clock.
    fn start_sound(&mut self, device: SoundDevice) -> SoundFeed;
    /// Start hearing the clicks, stamped on this clock; dropping the feed stops it.
    fn start_clicks(&mut self) -> Result<Box<dyn ClickFeed>, RecordingFailure>;
    /// Sleep until `due` after the clock's start, or until the stop.
    fn wait_until(&mut self, due: Duration) -> Result<ClockWake, RecordingFailure>;
    /// The time since the clock's start.
    fn now(&self) -> Duration;
}

/// A recording under way and where its file goes.
pub(super) struct Running<Engine> {
    pub(super) engine: Engine,
    pub(super) partial: PathBuf,
    pub(super) folder: PathBuf,
    screen: ScreenRectangle,
    /// The samples the writer took.
    pub(super) written: u64,
    /// A sample waits for its length.
    pub(super) holding: bool,
    pub(super) sound: Option<SoundRun>,
    /// The sources asked for, and those that could not be recorded.
    pub(super) tracks: Tracks,
    pub(super) sound_lost: Tracks,
    /// The captures' threads, stopped, let go once the file is finished.
    pub(super) sound_threads: Vec<SoundWorker>,
    /// The click rings, when asked for.
    clicks: Option<ClickRun>,
}

/// How the recording loop ended.
pub(super) enum Ending {
    Asked,
    Stopped(StopReason),
}

/// How often the partial's size is read while it records.
const SIZE_LOOK: Duration = Duration::from_secs(1);

/// Run `request` to its end, reporting each outcome as it comes. Stops when
/// `controls` say so or the host's wait sees the stop.
pub(super) fn run_recording<Host: RecordingHost>(
    request: &RecordingRequest,
    host: &mut Host,
    controls: &RecordingControls,
    report: &mut dyn FnMut(RecordingOutcome),
) {
    let (mut running, started) = match start(request, host) {
        Ok(start) => start,
        Err(cause) => {
            eprintln!("hexway: the recording did not start: {cause}");
            report(RecordingOutcome::Failed { cause, kept: None });
            return;
        }
    };
    let mut timeline = RecordTimeline::new();
    let mut started = Some(started);
    let ending = record(host, (&mut running, &mut timeline), controls, &mut || {
        started.take().into_iter().for_each(&mut *report);
    });
    if controls.discard.load(Ordering::SeqCst) {
        let Running { engine, partial, sound, .. } = running;
        // Every capture's stop raised before any thread is waited for.
        drop(sound.map(SoundRun::abandon));
        drop(engine);
        return report(match remove_discarded_partial(&partial) {
            Ok(()) => RecordingOutcome::Discarded,
            Err((cause, kept)) => RecordingOutcome::Failed { cause, kept: Some(kept) },
        });
    }
    let ending = write_last(&mut running, ending, &timeline);
    let ending = close_sound(&mut running, ending);
    let sound_threads = std::mem::take(&mut running.sound_threads);
    report(finish(running, ending, &timeline, &request.stem));
    drop(sound_threads);
}

/// Tick until the stop or a reason of its own; `first_frame` runs once the
/// first frame is held.
fn record<Host: RecordingHost>(
    host: &mut Host,
    (running, timeline): (&mut Running<Host::Engine>, &mut RecordTimeline),
    controls: &RecordingControls,
    first_frame: &mut dyn FnMut(),
) -> Ending {
    let mut checks = SpaceChecks::from(host.now());
    let mut size_due = host.now() + SIZE_LOOK;
    // A local, so every way out of the loop stops the hook.
    let mut clicks = start_feed(host, running.clicks.is_some() && running.engine.draws_rings());
    loop {
        if controls.stop.load(Ordering::SeqCst) {
            return Ending::Asked;
        }
        match host.wait_until(timeline.next_due()) {
            Ok(ClockWake::Due) => {}
            Ok(ClockWake::Stopped) => return Ending::Asked,
            Err(failure) => return Ending::Stopped(StopReason::Fault(failure)),
        }
        let now = host.now();
        if checks.due(now) {
            if !keeps_recording(host.free_space(&running.folder)) {
                return Ending::Stopped(StopReason::LowSpace);
            }
            // A second net beside the capture's own notice of a closed item.
            if !host.screen_present(running.screen) {
                return Ending::Stopped(StopReason::ScreenGone);
            }
        }
        if now >= size_due {
            size_due = now + SIZE_LOOK;
            let bytes = std::fs::metadata(&running.partial).map_or(0, |metadata| metadata.len());
            controls.bytes.store(bytes, Ordering::Relaxed);
        }
        let new_frame = match running.engine.take_newest_frame() {
            Ok(FrameNews::New) => true,
            Ok(FrameNews::Same) => false,
            Ok(FrameNews::ScreenChanged) => return Ending::Stopped(StopReason::ScreenChanged),
            Ok(FrameNews::ScreenGone) => return Ending::Stopped(StopReason::ScreenGone),
            Err(failure) => return Ending::Stopped(StopReason::Fault(failure)),
        };
        match advance(running, timeline, (now, new_frame), controls.pause.load(Ordering::SeqCst), &mut clicks) {
            Ok(true) => first_frame(),
            Ok(false) => {}
            Err(failure) => return Ending::Stopped(StopReason::Fault(failure)),
        }
        let Running { engine, sound, .. } = running;
        if let Some(Err(failure)) = sound.as_mut().map(|sound| sound.write(engine, now, controls)) {
            return Ending::Stopped(StopReason::Fault(failure));
        }
    }
}
