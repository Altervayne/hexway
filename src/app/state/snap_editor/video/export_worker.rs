//! The `snap-export` worker: one export of an edited recording, on a thread
//! of its own with its own Media Foundation, decoding device and render
//! device, so neither the UI nor the player ever waits on it. It reads what
//! the source's video really spends, works out the plan, paints each plate
//! once and lists the pixelated regions (`plates`), then writes the kept
//! frames to a partial file beside where the export goes, each followed by
//! the sound up to its end, cut to
//! the same runs (`export_sound`); the finished partial then takes its place
//! (`output`). The cancel is read after every frame and once more right
//! before the partial takes its place; the progress is a percent, signalled
//! when it changes. A cancel or a failure deletes the partial it made; the
//! outcome waits for the UI, signalled once. Without a hardware encoder an
//! output past the software encoder's 1080p is refused before anything is
//! written, as is one the volume has no room for, and so is one the hardware
//! encoder will only write with B-frames. A source whose rate cannot be read
//! is taken to spend what the recorder aims at for its size.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

// -- Crate Imports --
use super::export_guard::guarded;
use super::export_sound::SoundTrack;
use super::history::RecordingFollow;
use super::output::{OutputFailure, OutputTo, finish};
use super::player::PlayerRelease;
use super::plates::{export_mosaics, paint_plates};
use crate::app::loop_worker::LoopWorker;
use crate::app::workers::WorkerSpawnError;
use crate::platform::{
    ExportFormat, ExportRun, ExportSource, SoundSource, SystemEvent, VideoEditFailure, VideoEditStep, WorkerPoster, average_bitrate,
    free_space, probe_video_encoders, start_media, stored_video,
};
use crate::render::RenderDevice;
use crate::screen_tools::{
    DocumentState, ExportPlan, FRAMES_PER_SECOND, SOFTWARE_LIMIT, export_estimate, export_has_room, sound_pieces, source_rate,
};

/// What to export.
pub(in crate::app::state::snap_editor) struct ExportRequest {
    /// The recording read.
    pub(in crate::app::state::snap_editor) source: PathBuf,
    /// Where the export goes.
    pub(in crate::app::state::snap_editor) to: OutputTo,
    /// The document's marks, crop and kept parts at the export.
    pub(in crate::app::state::snap_editor) state: DocumentState,
    /// A still pixel to a DIP of the screen the recording was made on.
    pub(in crate::app::state::snap_editor) scale: f32,
    /// The player on the recording, let go before the export takes its name.
    pub(in crate::app::state::snap_editor) release: Option<PlayerRelease>,
    /// The recording's history entry, which follows a Replace.
    pub(in crate::app::state::snap_editor) entry: Option<RecordingFollow>,
}

/// What an export wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state::snap_editor) struct Exported {
    pub(in crate::app::state::snap_editor) duration_ms: u64,
    pub(in crate::app::state::snap_editor) width: u32,
    pub(in crate::app::state::snap_editor) height: u32,
    /// It holds the recording's sound.
    pub(in crate::app::state::snap_editor) sound: bool,
}

/// Why an export wrote nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state::snap_editor) enum ExportFailure {
    /// Reading, drawing on or writing the video failed.
    Video(VideoEditFailure),
    /// The marks could not be painted.
    Plates,
    /// No part of the recording is left to write.
    NothingKept,
    /// The export's thread panicked.
    Panicked,
    /// The output is larger than the software encoder takes, and there is
    /// no hardware encoder.
    NeedsHardware,
    /// The volume has no room for the export and the floor beside it: the
    /// bytes the export is expected to take.
    NoRoom(u64),
    /// The export was written but not put where it goes.
    Output(OutputFailure),
}

impl From<VideoEditFailure> for ExportFailure {
    fn from(failure: VideoEditFailure) -> ExportFailure {
        ExportFailure::Video(failure)
    }
}

/// How an export ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state::snap_editor) enum ExportOutcome {
    /// The export is saved at `path`.
    Saved { path: PathBuf, exported: Exported },
    /// Cancelled; the partial is gone.
    Cancelled,
    /// Failed; the partial is gone.
    Failed(ExportFailure),
}

/// What the worker and the UI share.
#[derive(Default)]
pub(super) struct ExportShared {
    cancel: AtomicBool,
    percent: AtomicU32,
    outcome: Mutex<Option<ExportOutcome>>,
}

/// An export under way. Dropping it cancels the export and lets its thread
/// go without waiting: the thread ends on its own at the next frame, or
/// right before its partial would take its place, and takes the partial
/// away.
pub(in crate::app::state::snap_editor) struct ExportJob {
    shared: Arc<ExportShared>,
    worker: Option<LoopWorker<()>>,
}

impl ExportJob {
    /// Start exporting `request`, waking the UI through `poster`.
    pub(in crate::app::state::snap_editor) fn start(request: ExportRequest, poster: WorkerPoster) -> Result<ExportJob, WorkerSpawnError> {
        let shared = Arc::new(ExportShared::default());
        let worker_shared = Arc::clone(&shared);
        let worker = LoopWorker::spawn("snap-export", move |_, _| run_export(&request, &worker_shared, poster))?;
        Ok(ExportJob { shared, worker: Some(worker) })
    }

    /// How much is written, in percent of the output.
    pub(in crate::app::state::snap_editor) fn percent(&self) -> u32 {
        self.shared.percent.load(Ordering::Relaxed)
    }

    /// Stop before the next frame, or before the written export takes its
    /// place; the outcome says so. One already taking its place is not
    /// stopped.
    pub(in crate::app::state::snap_editor) fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
    }

    /// The outcome, once, when the export has ended.
    pub(in crate::app::state::snap_editor) fn take_outcome(&self) -> Option<ExportOutcome> {
        self.shared.outcome.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl Drop for ExportJob {
    fn drop(&mut self) {
        self.cancel();
        self.worker.take().into_iter().for_each(LoopWorker::release);
    }
}

/// Run the export on the worker's thread and hand over its outcome.
fn run_export(request: &ExportRequest, shared: &ExportShared, poster: WorkerPoster) {
    let outcome = match request.to.partial() {
        Ok(partial) => guarded(&partial, || write_and_finish(request, &partial, shared, poster)),
        Err(failure) => ExportOutcome::Failed(ExportFailure::Output(failure)),
    };
    if let ExportOutcome::Failed(failure) = &outcome {
        eprintln!("hexway: an export failed: {failure:?}");
    }
    *shared.outcome.lock().unwrap_or_else(PoisonError::into_inner) = Some(outcome);
    if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
        eprintln!("hexway: the export's end could not be signalled: {error}");
    }
}

/// Write the export to `partial`, then put it where it goes; a partial
/// left by a cancel or a failure is removed.
fn write_and_finish(request: &ExportRequest, partial: &Path, shared: &ExportShared, poster: WorkerPoster) -> ExportOutcome {
    let mut made = false;
    let hardware = probe_video_encoders().is_ok_and(|probe| probe.hardware);
    let written = match start_media() {
        // Every Media Foundation object goes before Media Foundation does.
        Ok(media) => {
            let written = export(request, partial, (shared, poster), hardware, &mut made);
            drop(media);
            written
        }
        Err(failure) => Err(failure.into()),
    };
    match written {
        Ok(Some(exported)) => match finish(request, partial, exported, &shared.cancel) {
            Ok(Some(path)) => ExportOutcome::Saved { path, exported },
            Ok(None) => ExportOutcome::Cancelled,
            Err(failure) => ExportOutcome::Failed(ExportFailure::Output(failure)),
        },
        cancelled_or_failed => {
            if made && let Err(error) = std::fs::remove_file(partial) {
                eprintln!("hexway: an export's partial file could not be removed ({error})");
            }
            cancelled_or_failed.map_or_else(ExportOutcome::Failed, |_| ExportOutcome::Cancelled)
        }
    }
}

/// Write the export to `partial`, on the hardware encoder when `hardware`,
/// on a thread where Media Foundation runs; `made` says when the partial
/// file exists. Nothing when it was cancelled.
pub(super) fn export(
    request: &ExportRequest,
    partial: &Path,
    (shared, poster): (&ExportShared, WorkerPoster),
    hardware: bool,
    made: &mut bool,
) -> Result<Option<Exported>, ExportFailure> {
    let state = &request.state;
    let kept = state.kept.as_ref().ok_or(ExportFailure::NothingKept)?;
    let source = ExportSource::open(&request.source)?;
    let facts = source.facts();
    let spent = stored_video(&request.source)?.bits_per_second().or(facts.bits_per_second.map(f64::from));
    let source_bits = source_rate(spent, average_bitrate(facts.width, facts.height, FRAMES_PER_SECOND));
    let plan = ExportPlan::new(kept, (facts.width, facts.height), state.crop, source_bits, &state.marks).ok_or(ExportFailure::NothingKept)?;
    let (width, height) = (plan.area[2], plan.area[3]);
    let software_fits = width.max(height) <= SOFTWARE_LIMIT.longest && width.min(height) <= SOFTWARE_LIMIT.shortest;
    if !hardware && !software_fits {
        return Err(ExportFailure::NeedsHardware);
    }
    let estimate = export_estimate((plan.output_length() / 10_000) as u64, plan.target_bits);
    if !export_has_room(partial.parent().and_then(free_space), estimate) {
        return Err(ExportFailure::NoRoom(estimate));
    }
    let plates = RenderDevice::new()
        .and_then(|device| paint_plates(&device, &plan, &state.marks, request.scale))
        .map_err(|error| {
            eprintln!("hexway: an export's marks could not be painted: {error:?}");
            ExportFailure::Plates
        })?;
    let sound = facts.has_sound.then(|| SoundSource::open(&request.source)).transpose().unwrap_or_else(|failure| {
        eprintln!("hexway: an export goes without its sound: {failure}");
        None
    });
    let format = ExportFormat { area: plan.area, target_bits: plan.target_bits, hardware, software_fits, sound: sound.is_some() };
    let runs = plan.timed_runs().into_iter().map(|(start, end, output)| ExportRun { start, end, output }).collect();
    let mosaics = export_mosaics(&plan, &state.marks, (facts.width, facts.height));
    let mut transcode = source.begin(partial, format, runs, (&plates, &mosaics)).map_err(|failure| match failure.step {
        VideoEditStep::BFrames => ExportFailure::NeedsHardware,
        _ => ExportFailure::Video(failure),
    })?;
    *made = true;
    drop(plates);
    let has_sound = sound.is_some();
    let mut track = sound.map(|source| SoundTrack::new(source, sound_pieces(&plan.runs)));
    let total = plan.output_length().max(1);
    while let Some(written) = transcode.step()? {
        if let Some(track) = &mut track {
            track.write_to(&mut transcode, written)?;
        }
        let percent = (written.clamp(0, total) * 100 / total) as u32;
        if shared.percent.swap(percent, Ordering::Relaxed) != percent {
            // A lost wake only leaves the bar a percent behind until the next.
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        }
        if shared.cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
    }
    if let Some(track) = &mut track {
        track.write_to(&mut transcode, i64::MAX)?;
    }
    transcode.finish()?;
    let duration_ms = (plan.output_length() / 10_000) as u64;
    Ok(Some(Exported { duration_ms, width, height, sound: has_sound }))
}
