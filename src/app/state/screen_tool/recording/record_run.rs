//! One recording, from its request to its last outcome, against what the
//! recording thread can do (`RecordingHost`) and the recorder it opens
//! (`RecordingEngine`), so the whole run is tested on stand-ins. The start
//! checks the folder, the room left and the area, probes the encoders and
//! opens the recorder on the first free partial name (`record_file`). Each
//! tick then takes the newest frame, writes the sample held before it with
//! its full length and holds the new one; the run is said to have started
//! once the first frame is held, never before. While paused, ticks pass with
//! nothing written. Every second the partial's size is read, and every 5
//! seconds the room left is read and the screen looked for. A stop, or a
//! reason of its own, writes the last sample and finishes the file, which is
//! then renamed to the first free real name; a discard closes it and removes
//! it instead. A run that wrote no frame removes its empty partial; any
//! other keeps its partial when it cannot become a real file, and says where.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

// -- Crate Imports --
use super::record_file::{open_partial, remove_discarded_partial, remove_empty_partial, rename_finished};
use super::{RecordTo, RecordedFile, RecordingCause, RecordingControls, RecordingOutcome, RecordingRequest, StopReason};
use crate::platform::{ClockWake, EncoderProbe, FrameNews, RecordingFailure, RecordingSetup, ScreenRectangle};
use crate::screen_tools::{
    FRAMES_PER_SECOND, HARDWARE_LIMIT, MAXIMUM_SUFFIX, RecordTimeline, SOFTWARE_LIMIT, SpaceChecks, StartSpace,
    VirtualRect, encoded_size, keeps_recording, recorded_area, start_space,
};

/// The recorder a run drives: the platform's, or a stand-in in tests.
pub(super) trait RecordingEngine {
    /// Take the newest frame when one came.
    fn take_newest_frame(&mut self) -> Result<FrameNews, RecordingFailure>;
    /// Hold the newest frame as the sample at `time`, in 100-nanosecond
    /// units, until its length is known.
    fn hold_frame(&mut self, time: i64) -> Result<(), RecordingFailure>;
    /// Write the held sample lasting `length`, in 100-nanosecond units.
    fn write_held(&mut self, length: i64) -> Result<(), RecordingFailure>;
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
    /// Sleep until `due` after the clock's start, or until the stop.
    fn wait_until(&mut self, due: Duration) -> Result<ClockWake, RecordingFailure>;
    /// The time since the clock's start.
    fn now(&self) -> Duration;
}

/// A recording under way and where its file goes.
struct Running<Engine> {
    engine: Engine,
    partial: PathBuf,
    folder: PathBuf,
    screen: ScreenRectangle,
    /// The samples the writer took.
    written: u64,
    /// A sample waits for its length.
    holding: bool,
}

/// How the recording loop ended.
enum Ending {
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
        let Running { engine, partial, .. } = running;
        drop(engine);
        return report(match remove_discarded_partial(&partial) {
            Ok(()) => RecordingOutcome::Discarded,
            Err((cause, kept)) => RecordingOutcome::Failed { cause, kept: Some(kept) },
        });
    }
    let ending = write_last(&mut running, ending, &timeline);
    report(finish(running, ending, &timeline, &request.stem));
}

/// Everything up to the first tick: the running recording and its Started.
fn start<Host: RecordingHost>(
    request: &RecordingRequest,
    host: &mut Host,
) -> Result<(Running<Host::Engine>, RecordingOutcome), RecordingCause> {
    let folder = host.folder(&request.save_to).filter(|folder| folder.is_dir()).ok_or(RecordingCause::NoFolder)?;
    if start_space(host.free_space(&folder)) == StartSpace::Refused {
        return Err(RecordingCause::NoSpace);
    }
    let screen = request.screen;
    let bounds = VirtualRect { left: screen.left, top: screen.top, right: screen.right, bottom: screen.bottom };
    let area = recorded_area(request.area, bounds, request.border).ok_or(RecordingCause::AreaTooSmall)?;
    let probe = host.probe().map_err(RecordingCause::Engine)?;
    if !probe.hardware && !probe.software {
        return Err(RecordingCause::NoEncoder);
    }
    let software = !probe.hardware;
    if software {
        host.lower_priority();
    }
    let limit = if software { SOFTWARE_LIMIT } else { HARDWARE_LIMIT };
    let (left, top) = (area.left as i32, area.top as i32);
    let mut setup = RecordingSetup {
        screen,
        area: ScreenRectangle { left, top, right: left + area.width as i32, bottom: top + area.height as i32 },
        encoded: encoded_size(area.width, area.height, limit),
        frame_rate: FRAMES_PER_SECOND,
        pointer: request.pointer,
        hardware: !software,
        partial: PathBuf::new(),
    };
    let engine = open_partial(host, &folder, &request.stem, &mut setup)?;
    let running = Running { engine, partial: setup.partial, folder, screen, written: 0, holding: false };
    Ok((running, RecordingOutcome::Started { software }))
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
        if controls.pause.load(Ordering::SeqCst) {
            timeline.pass(now);
            continue;
        }
        let Some(sample) = timeline.on_tick(now, new_frame) else {
            continue;
        };
        if let Some(length) = sample.previous_length {
            if let Err(failure) = write_held(running, length) {
                return Ending::Stopped(StopReason::Fault(failure));
            }
        }
        if let Err(failure) = running.engine.hold_frame(sample.time) {
            return Ending::Stopped(StopReason::Fault(failure));
        }
        running.holding = true;
        first_frame();
    }
}

fn write_held<Engine: RecordingEngine>(running: &mut Running<Engine>, length: i64) -> Result<(), RecordingFailure> {
    running.holding = false;
    running.engine.write_held(length)?;
    running.written += 1;
    Ok(())
}

/// Write the sample still held, one tick long, unless a fault ended the
/// loop: a write after a fault would meet the same fault.
fn write_last<Engine: RecordingEngine>(running: &mut Running<Engine>, ending: Ending, timeline: &RecordTimeline) -> Ending {
    let length = timeline.closing_length().filter(|_| running.holding);
    match (ending, length) {
        (Ending::Stopped(StopReason::Fault(failure)), _) => Ending::Stopped(StopReason::Fault(failure)),
        (ending, Some(length)) => match write_held(running, length) {
            Ok(()) => ending,
            Err(failure) => Ending::Stopped(StopReason::Fault(failure)),
        },
        (ending, None) => ending,
    }
}

/// Finish the file and give it its real name, or say why it has none.
fn finish<Engine: RecordingEngine>(
    running: Running<Engine>,
    ending: Ending,
    timeline: &RecordTimeline,
    stem: &str,
) -> RecordingOutcome {
    let Running { engine, partial, folder, written, .. } = running;
    let fault = match &ending {
        Ending::Stopped(StopReason::Fault(failure)) => {
            eprintln!("hexway: the recording stopped: {failure}");
            Some(*failure)
        }
        _ => None,
    };
    if written == 0 {
        // The partial holds no frame: closed, then removed.
        drop(engine);
        remove_empty_partial(&partial);
        let cause = fault.map_or(RecordingCause::NoFrames, RecordingCause::Engine);
        eprintln!("hexway: the recording saved nothing: {cause}");
        return RecordingOutcome::Failed { cause, kept: None };
    }
    if let Err(failure) = engine.finish() {
        eprintln!("hexway: the recording's file was not finished: {failure}; its partial file is kept");
        let cause = RecordingCause::Engine(fault.unwrap_or(failure));
        return RecordingOutcome::Failed { cause, kept: Some(partial) };
    }
    match rename_finished(&partial, &folder, stem, MAXIMUM_SUFFIX) {
        Ok(path) => {
            let bytes = std::fs::metadata(&path).ok().map(|metadata| metadata.len());
            let file = RecordedFile { path, length: timeline.covered(), bytes };
            match ending {
                Ending::Asked => RecordingOutcome::Finished(file),
                Ending::Stopped(reason) => RecordingOutcome::Stopped { reason, file },
            }
        }
        Err(cause) => {
            eprintln!("hexway: the recording was not saved: {cause}; its partial file is kept");
            RecordingOutcome::Failed { cause, kept: Some(partial) }
        }
    }
}
