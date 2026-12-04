//! The `snap-export` worker: one export of an edited recording, on a thread
//! of its own with its own Media Foundation, decoding device and render
//! device, so neither the UI nor the player ever waits on it. It reads what
//! the source's video really spends, works out the plan, paints each plate
//! once (`plates`), then writes the kept frames to the partial file, each
//! followed by the sound up to its end, cut to the same runs. The cancel is
//! read after every frame; the progress is a percent, signalled when it
//! changes. A cancel or a failure deletes the partial it made; the outcome
//! waits for the UI, signalled once. Without a hardware encoder an output
//! past the software encoder's 1080p is refused before anything is written.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

// -- Crate Imports --
use super::plates::paint_plates;
use crate::app::loop_worker::LoopWorker;
use crate::app::workers::WorkerSpawnError;
use crate::platform::{
    ExportFormat, ExportRun, ExportSource, SoundSource, SystemEvent, Transcode, VideoEditFailure, WorkerPoster, probe_video_encoders,
    start_media, stored_video,
};
use crate::render::RenderDevice;
use crate::screen_tools::{DocumentState, ExportPlan, PieceCut, SOFTWARE_LIMIT, SoundPiece, sound_pieces};

/// What to export.
pub(in crate::app) struct ExportRequest {
    /// The recording read.
    pub(in crate::app) source: PathBuf,
    /// The new file written; a file already there refuses the export.
    pub(in crate::app) partial: PathBuf,
    /// The document's marks, crop and kept parts at the export.
    pub(in crate::app) state: DocumentState,
    /// A still pixel to a DIP of the screen the recording was made on.
    pub(in crate::app) scale: f32,
}

/// Why an export wrote nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ExportFailure {
    /// Reading, drawing on or writing the video failed.
    Video(VideoEditFailure),
    /// The marks could not be painted.
    Plates,
    /// No part of the recording is left to write.
    NothingKept,
    /// The output is larger than the software encoder takes, and there is
    /// no hardware encoder.
    NeedsHardware,
}

impl From<VideoEditFailure> for ExportFailure {
    fn from(failure: VideoEditFailure) -> ExportFailure {
        ExportFailure::Video(failure)
    }
}

/// How an export ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ExportOutcome {
    /// The partial holds the finished export, this long and this large.
    Written { duration_ms: u64, width: u32, height: u32 },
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

/// An export under way. Dropping it cancels the export and waits for it.
pub(in crate::app) struct ExportJob {
    shared: Arc<ExportShared>,
    _worker: LoopWorker<()>,
}

impl ExportJob {
    /// Start exporting `request`, waking the UI through `poster`.
    pub(in crate::app) fn start(request: ExportRequest, poster: WorkerPoster) -> Result<ExportJob, WorkerSpawnError> {
        let shared = Arc::new(ExportShared::default());
        let worker_shared = Arc::clone(&shared);
        let worker = LoopWorker::spawn("snap-export", move |_, _| run_export(&request, &worker_shared, poster))?;
        Ok(ExportJob { shared, _worker: worker })
    }

    /// How much is written, in percent of the output.
    pub(in crate::app) fn percent(&self) -> u32 {
        self.shared.percent.load(Ordering::Relaxed)
    }

    /// Stop before the next frame; the outcome says so.
    pub(in crate::app) fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
    }

    /// The outcome, once, when the export has ended.
    pub(in crate::app) fn take_outcome(&self) -> Option<ExportOutcome> {
        self.shared.outcome.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl Drop for ExportJob {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Run the export on the worker's thread and hand over its outcome.
fn run_export(request: &ExportRequest, shared: &ExportShared, poster: WorkerPoster) {
    let mut made = false;
    let hardware = probe_video_encoders().is_ok_and(|probe| probe.hardware);
    let outcome = match start_media() {
        // Every Media Foundation object goes before Media Foundation does.
        Ok(media) => {
            let outcome = export(request, (shared, poster), hardware, &mut made);
            drop(media);
            outcome
        }
        Err(failure) => Err(failure.into()),
    };
    let outcome = outcome.unwrap_or_else(ExportOutcome::Failed);
    if let ExportOutcome::Failed(failure) = outcome {
        eprintln!("hexway: an export failed: {failure:?}");
    }
    if made
        && !matches!(outcome, ExportOutcome::Written { .. })
        && let Err(error) = std::fs::remove_file(&request.partial)
    {
        eprintln!("hexway: an export's partial file could not be removed ({error})");
    }
    *shared.outcome.lock().unwrap_or_else(PoisonError::into_inner) = Some(outcome);
    if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
        eprintln!("hexway: the export's end could not be signalled: {error}");
    }
}

/// Write the export, on the hardware encoder when `hardware`, on a thread
/// where Media Foundation runs; `made` says when the partial file exists.
pub(super) fn export(
    request: &ExportRequest,
    (shared, poster): (&ExportShared, WorkerPoster),
    hardware: bool,
    made: &mut bool,
) -> Result<ExportOutcome, ExportFailure> {
    let state = &request.state;
    let kept = state.kept.as_ref().ok_or(ExportFailure::NothingKept)?;
    let source = ExportSource::open(&request.source)?;
    let facts = source.facts();
    let spent = stored_video(&request.source)?.bits_per_second().or(facts.bits_per_second.map(f64::from));
    let source_bits = spent.unwrap_or(0.0).min(f64::from(u32::MAX)) as u32;
    let plan = ExportPlan::new(kept, (facts.width, facts.height), state.crop, source_bits, &state.marks).ok_or(ExportFailure::NothingKept)?;
    let (width, height) = (plan.area[2], plan.area[3]);
    if !hardware && (width.max(height) > SOFTWARE_LIMIT.longest || width.min(height) > SOFTWARE_LIMIT.shortest) {
        return Err(ExportFailure::NeedsHardware);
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
    let format = ExportFormat { area: plan.area, target_bits: plan.target_bits, hardware, sound: sound.is_some() };
    let runs = plan.timed_runs().into_iter().map(|(start, end, output)| ExportRun { start, end, output }).collect();
    let mut transcode = source.begin(&request.partial, format, runs, &plates)?;
    *made = true;
    drop(plates);
    let mut track = sound.map(|source| SoundTrack { source, pieces: sound_pieces(&plan.runs), next: 0, cut: None, packet: Vec::new() });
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
            return Ok(ExportOutcome::Cancelled);
        }
    }
    if let Some(track) = &mut track {
        track.write_to(&mut transcode, i64::MAX)?;
    }
    transcode.finish()?;
    let duration_ms = (plan.output_length() / 10_000) as u64;
    Ok(ExportOutcome::Written { duration_ms, width, height })
}

/// The export's sound: the source's, read a piece at a time from a seek to
/// the piece's start, cut as it comes.
struct SoundTrack {
    source: SoundSource,
    pieces: Vec<SoundPiece>,
    /// The piece read after the one being cut.
    next: usize,
    cut: Option<PieceCut>,
    packet: Vec<i16>,
}

impl SoundTrack {
    /// Write the sound up to output time `until`, in 100-nanosecond units,
    /// or past it to the end of the packet that reaches it.
    fn write_to(&mut self, transcode: &mut Transcode, until: i64) -> Result<(), VideoEditFailure> {
        loop {
            if self.cut.is_none_or(|cut| cut.is_done()) {
                let Some(&piece) = self.pieces.get(self.next) else {
                    return Ok(());
                };
                let (ms, from) = piece.seek_point();
                self.source.seek(ms)?;
                (self.next, self.cut) = (self.next + 1, Some(PieceCut::new(piece, from)));
            }
            let Some(cut) = self.cut.as_mut() else {
                return Ok(());
            };
            if cut.given_to() >= until {
                return Ok(());
            }
            self.packet.clear();
            if !self.source.ended() {
                self.source.read(&mut self.packet)?;
            }
            let block = if self.packet.is_empty() { cut.rest() } else { cut.take(&self.packet) };
            if let Some(block) = block {
                transcode.write_sound(block.time, block.length, &block.samples)?;
            }
        }
    }
}
