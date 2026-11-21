//! What becomes of a capture once it is cut: the snap output worker encodes
//! it as a PNG, saves that to the Screenshots folder or the person's chosen
//! one, and scales thumbnails, each its own job so the clipboard never waits
//! for a save; it also reads the text in a Text-mode crop, writes the
//! kind, mode and loupe a session left to Hexsnap's state and what an editor
//! closed with to its `[editor]` section, and writes a
//! still's history thumbnail from the pixels it already holds. It runs in
//! the multithreaded apartment,
//! off the UI thread, and queues each outcome for it; the signal is a
//! pending event, so an answer is never dropped. An outcome names the
//! capture it answers by serial, so one for a capture already replaced is
//! dropped by the caller. The PNG comes back with the outcome so the UI
//! thread can put the same bytes on the clipboard, saved or not.

// -- Std Imports --
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime};

// -- Crate Imports --
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::config::module_history::{EntryId, master_size, write_master};
use crate::config::{EditorChange, StateChange, hexsnap_state_path, save_editor_state, save_snap_state};
use crate::locale::{Catalog, TextKey};
use super::snap_save::{SaveFailure, save_file};
use super::snap_text::read_text;
use crate::platform::{
    ImagePixels, LocalTime, RecognitionError, SystemEvent, WorkerPoster, current_local_time, default_screenshots_folder,
    encode_image, free_space, largest_recognized_side, recognize_text, scale_image,
};
use crate::screen_tools::{FileKind, StampTime, file_stem};
use crate::ui::copy::SNAP_FILE_SCREENSHOT;

const RECORDING_WORD: TextKey = TextKey::new("snap_file.recording");
const RECORDINGS_FOLDER: TextKey = TextKey::new("snap_file.recordings_folder");

/// Where a still is saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SaveTo {
    /// The Screenshots folder, which the platform makes when it is missing.
    Screenshots,
    /// The person's chosen folder, which is never made.
    Chosen(PathBuf),
}

/// One job for the worker. A capture is encoded first and saved as its own
/// job, so the clipboard never waits for a slow folder.
pub(super) enum SnapWork {
    /// Encode the image as a PNG.
    Encode(ImagePixels),
    /// Save an encoded PNG to `save_to` under `stem`.
    Save { png: Arc<[u8]>, save_to: SaveTo, stem: String },
    /// Scale the image to `width` by `height`.
    Thumbnail { image: ImagePixels, width: u32, height: u32 },
    /// Write one change to Hexsnap's state, or to its editor's.
    State(StateChange),
    Editor(EditorChange),
    /// Read the text in the image.
    Recognize(ImagePixels),
    /// Write the image's history thumbnail, entry `id`'s master of
    /// revision `rev`, beside the store in `folder`.
    HistoryMaster { image: ImagePixels, id: EntryId, rev: u32, folder: PathBuf },
}

/// A job and the capture that asked for it.
pub(super) struct SnapRequest {
    pub(super) serial: u64,
    pub(super) work: SnapWork,
}

/// What a job came to.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum SnapResult {
    /// The PNG, shared from here on, never copied; `None` when the image
    /// could not be encoded.
    Encoded(Option<Arc<[u8]>>),
    /// Where the PNG was saved, or why not.
    Saved(Result<PathBuf, SaveFailure>),
    /// The scaled image, when it could be made.
    Thumbnail(Option<ImagePixels>),
    /// The state was written, or why not; with nowhere to write it, that was
    /// said and nothing was tried.
    State(Result<(), String>),
    /// The lines read, or why none were.
    Recognized(Result<Vec<String>, RecognitionError>),
    /// The history thumbnail was written, or why not was said.
    HistoryMaster,
    /// Not done: the worker was asked to stop, and nothing reads it now.
    Skipped,
}

impl SnapWork {
    /// Whether it is still done once the worker is asked to stop: a save,
    /// and a change to Hexsnap's state. An encoding, a thumbnail, a reading
    /// and a history thumbnail are for a UI thread that reads them no more,
    /// and a thumbnail written then would name an entry never noted.
    fn served_at_stop(&self) -> bool {
        matches!(self, SnapWork::Save { .. } | SnapWork::State(_) | SnapWork::Editor(_))
    }
}

/// The answer to one request.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct SnapOutcome {
    pub(super) serial: u64,
    pub(super) result: SnapResult,
}

/// The running worker and what it queued.
pub(super) struct SnapOutput {
    worker: RequestWorker<SnapRequest>,
    outcomes: OutcomeQueue<SnapOutcome>,
    /// Set as the worker is asked to stop: only what `served_at_stop` keeps
    /// is done after it.
    stopping: Arc<AtomicBool>,
    /// The saves asked and not answered yet.
    saves_out: Cell<u32>,
}

impl SnapOutput {
    /// Start the worker; each answer wakes the UI thread through `poster`.
    pub(super) fn spawn(poster: WorkerPoster) -> Result<SnapOutput, WorkerSpawnError> {
        let outcomes = outcome_queue();
        let stopping = Arc::new(AtomicBool::new(false));
        let asked_to_stop = Arc::clone(&stopping);
        let worker = RequestWorker::spawn_multithreaded(
            "snap-output",
            ServeOrder::InOrderPromptly,
            std::sync::Arc::clone(&outcomes),
            move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: the saved capture could not be reported: {error}");
                }
            },
            move |request: SnapRequest, _| serve_unless_stopping(request, asked_to_stop.load(Ordering::SeqCst)),
        )?;
        Ok(SnapOutput { worker, outcomes, stopping, saves_out: Cell::new(0) })
    }

    /// Ask for a job. Returns false when the worker has stopped.
    pub(super) fn request(&self, request: SnapRequest) -> bool {
        let save = matches!(request.work, SnapWork::Save { .. });
        let asked = self.worker.request(request);
        if asked && save {
            self.saves_out.set(self.saves_out.get() + 1);
        }
        asked
    }

    /// The jobs answered since the last look.
    pub(super) fn answered(&self) -> Vec<SnapOutcome> {
        let answered = take_outcomes(&self.outcomes);
        self.saves_out.set(saves_left(self.saves_out.get(), &answered));
        answered
    }

    /// Whether a save was asked and has not answered: a still being saved,
    /// or one a newer capture replaced while it was.
    pub(super) fn saves_awaited(&self) -> bool {
        self.saves_out.get() > 0 && !self.worker.has_ended()
    }

    /// Whether the worker's thread has ended (while the app runs, only a job
    /// that panicked ends it), so nothing it was asked will be answered.
    pub(super) fn has_ended(&self) -> bool {
        self.worker.has_ended()
    }

    /// Ask the worker to stop once the jobs handed over are done, without
    /// waiting: a capture asked to be saved is saved first, and what no one
    /// reads any more is skipped.
    pub(super) fn signal_stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        self.worker.signal_stop_after_queue();
    }

    /// Wait for the worker until `deadline`. A save still under way then is
    /// left to the process exit, cut before its rename, so no file is ever
    /// half written under a real name.
    pub(super) fn finish_by(&mut self, deadline: Instant) {
        self.worker.finish_by(deadline);
    }
}

/// The saves still out of `out` once `answered` came: each save answers
/// once, whether it landed or failed.
fn saves_left(out: u32, answered: &[SnapOutcome]) -> u32 {
    let saves = answered.iter().filter(|outcome| matches!(outcome.result, SnapResult::Saved(_))).count();
    out.saturating_sub(u32::try_from(saves).unwrap_or(u32::MAX))
}

/// Do `request`, unless the worker is `stopping` and it is not kept then.
fn serve_unless_stopping(request: SnapRequest, stopping: bool) -> SnapOutcome {
    if stopping && !request.work.served_at_stop() {
        return SnapOutcome { serial: request.serial, result: SnapResult::Skipped };
    }
    serve(request)
}

fn serve(request: SnapRequest) -> SnapOutcome {
    let result = match request.work {
        SnapWork::Encode(image) => SnapResult::Encoded(match encode_image(&image) {
            Ok(png) => Some(Arc::from(png)),
            Err(error) => {
                eprintln!("hexway: a capture could not be encoded as a PNG ({error:?})");
                None
            }
        }),
        SnapWork::Save { png, save_to, stem } => SnapResult::Saved(save_png(save_to, &stem, &png)),
        SnapWork::Thumbnail { image, width, height } => SnapResult::Thumbnail(scale_image(&image, width, height).ok()),
        SnapWork::State(change) => match hexsnap_state_path() {
            Some(path) => SnapResult::State(save_snap_state(&path, change).map(|_| ()).map_err(|refused| refused.to_string())),
            None => {
                eprintln!("hexway: %LOCALAPPDATA% is unset; Hexsnap's last kind, mode and loupe are not kept");
                SnapResult::State(Ok(()))
            }
        },
        SnapWork::Editor(change) => SnapResult::State(keep_editor(hexsnap_state_path().as_deref(), change)),
        SnapWork::Recognize(image) => SnapResult::Recognized(read_text(&image, largest_recognized_side, recognize_text)),
        SnapWork::HistoryMaster { image, id, rev, folder } => {
            if let Err(reason) = write_history_master(image, &folder, &id, rev) {
                eprintln!("hexway: a screenshot's history thumbnail was not written ({reason})");
            }
            SnapResult::HistoryMaster
        }
    };
    SnapOutcome { serial: request.serial, result }
}

/// Write `change` to the `[editor]` section of the state file at `path`;
/// with no path, that is said and nothing is tried.
fn keep_editor(path: Option<&Path>, change: EditorChange) -> Result<(), String> {
    let Some(path) = path else {
        eprintln!("hexway: %LOCALAPPDATA% is unset; the Hexsnap editor's tool, inks and Done are not kept");
        return Ok(());
    };
    save_editor_state(path, change).map(|_| ()).map_err(|refused| refused.to_string())
}

/// Scale `image` down to its master's size, encode it and write it as
/// entry `id`'s master of revision `rev`.
pub(in crate::app::state) fn write_history_master(image: ImagePixels, folder: &Path, id: &EntryId, rev: u32) -> Result<(), String> {
    let (width, height) = master_size((image.width(), image.height()));
    let small = if (width, height) == (image.width(), image.height()) {
        image
    } else {
        scale_image(&image, width, height).map_err(|refusal| format!("{refusal:?}"))?
    };
    let png = encode_image(&small).map_err(|refusal| format!("{refusal:?}"))?;
    write_master(folder, id, rev, &png).map(|_| ()).map_err(|error| error.to_string())
}

fn save_png(place: SaveTo, stem: &str, png: &[u8]) -> Result<PathBuf, SaveFailure> {
    let folder = match place {
        SaveTo::Screenshots => default_screenshots_folder().ok_or(SaveFailure::NoFolder)?,
        SaveTo::Chosen(folder) => folder,
    };
    let free = free_space(&folder);
    save_file(&folder, stem, FileKind::Still, png, free, SystemTime::now())
}

// ##########
// # Naming #
// ##########

/// The local time as a file name stamp.
pub(super) fn stamp_of(time: &LocalTime) -> StampTime {
    StampTime { year: time.year, month: time.month, day: time.day, hour: time.hour, minute: time.minute, second: time.second }
}

/// The stem a file of `kind` made now is saved under, in the catalog's
/// language.
pub(super) fn stem_now(catalog: &Catalog, kind: FileKind) -> String {
    let word = match kind {
        FileKind::Still => SNAP_FILE_SCREENSHOT,
        FileKind::Recording => RECORDING_WORD,
    };
    file_stem(catalog.text(word), stamp_of(&current_local_time()))
}

/// The name of the folder recordings go in, inside Videos.
pub(in crate::app::state) fn recordings_folder_name(catalog: &Catalog) -> &str {
    catalog.text(RECORDINGS_FOLDER)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        SaveFailure, SaveTo, SnapOutcome, SnapRequest, SnapResult, SnapWork, keep_editor, recordings_folder_name, saves_left,
        serve, serve_unless_stopping, stamp_of, stem_now,
    };
    use crate::config::module_history::{EntryId, master_path};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{EditorChange, EditorInk, EditorState, HexColour, load_editor_state};
    use crate::locale::Catalog;
    use crate::platform::{ComApartment, ImagePixels, LocalTime};
    use crate::screen_tools::FileKind;

    #[test]
    fn what_an_editor_closed_with_is_written_to_its_section_custom_ink_and_all_and_kept_at_stop() {
        let scratch = ScratchDirectory::new("snap_output_editor_state");
        let path = scratch.path.join("state.ini");
        let closing = EditorState { ink: EditorInk::Custom, custom_ink: HexColour::parse("#3CC4D8"), ..EditorState::default() };
        assert_eq!(keep_editor(Some(&path), EditorChange::Remember(closing)), Ok(()));
        assert_eq!(keep_editor(Some(&path), EditorChange::Remember(closing)), Ok(()), "a second close rewrites it");
        let read = load_editor_state(Some(&path));
        assert_eq!((read.ink, read.custom_ink), (EditorInk::Custom, HexColour::parse("#3CC4D8")));
        let text = std::fs::read_to_string(&path).expect("written");
        assert_eq!(text.matches("[editor]").count(), 1, "one section");
        assert_eq!(keep_editor(None, EditorChange::Remember(closing)), Ok(()), "nowhere to write: said, not failed");
        assert!(SnapWork::Editor(EditorChange::Remember(closing)).served_at_stop(), "a quit still writes it");
    }

    fn image(width: u32, height: u32) -> ImagePixels {
        ImagePixels::new(width, height, [30, 60, 90, 255].repeat(width as usize * height as usize)).unwrap()
    }

    #[test]
    fn a_save_that_failed_answers_as_one_that_landed_and_the_count_comes_back_to_nothing() {
        let saved = |serial, result| SnapOutcome { serial, result: SnapResult::Saved(result) };
        let answered = [
            saved(1, Ok(std::path::PathBuf::from(r"C:\Pictures\Screenshot.png"))),
            SnapOutcome { serial: 1, result: SnapResult::Encoded(None) },
            saved(2, Err(SaveFailure::NoFolder)),
        ];
        assert_eq!(saves_left(2, &answered), 0, "a failed save is no longer awaited");
        assert_eq!(saves_left(3, &answered[2..]), 2);
        assert_eq!(saves_left(0, &answered), 0, "never below nothing");
    }

    #[test]
    fn an_encode_request_returns_the_png_and_a_save_request_saves_it_where_it_was_told() {
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("snap_output_save");
        let outcome = serve(SnapRequest { serial: 9, work: SnapWork::Encode(image(5, 4)) });
        assert_eq!(outcome.serial, 9);
        let SnapResult::Encoded(Some(png)) = outcome.result else { panic!("not encoded") };
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let stem = "Screenshot 2026-11-04 145203".to_owned();
        let work = SnapWork::Save { png: png.clone(), save_to: SaveTo::Chosen(scratch.path.clone()), stem };
        let SnapResult::Saved(Ok(path)) = serve(SnapRequest { serial: 9, work }).result else { panic!("not saved") };
        assert_eq!(path, scratch.path.join("Screenshot 2026-11-04 145203.png"));
        assert_eq!(std::fs::read(path).unwrap(), &*png);
    }

    #[test]
    fn once_stopping_a_save_is_still_made_and_what_no_one_reads_is_skipped() {
        let scratch = ScratchDirectory::new("snap_output_stopping");
        let folder = scratch.path.join("Hexsnap");
        let skipped = [
            SnapWork::Encode(image(4, 4)),
            SnapWork::Thumbnail { image: image(4, 4), width: 2, height: 2 },
            SnapWork::Recognize(image(4, 4)),
            SnapWork::HistoryMaster { image: image(4, 4), id: EntryId::from_parts(1_794_560_400, 9, 2).expect("in range"), rev: 1, folder: folder.clone() },
        ];
        for work in skipped {
            assert_eq!(serve_unless_stopping(SnapRequest { serial: 4, work }, true).result, SnapResult::Skipped);
        }
        assert!(!folder.exists(), "no thumbnail was written for an entry never noted");
        let work = SnapWork::Save { png: [1, 2, 3].into(), save_to: SaveTo::Chosen(scratch.path.clone()), stem: "kept".to_owned() };
        let SnapResult::Saved(Ok(path)) = serve_unless_stopping(SnapRequest { serial: 5, work }, true).result else { panic!("not saved") };
        assert_eq!(std::fs::read(path).unwrap(), [1, 2, 3], "the capture asked to be saved is saved");
    }

    #[test]
    fn the_default_folder_is_not_a_chosen_one() {
        // Never served here: that would make a folder in the real Pictures.
        assert_ne!(SaveTo::Screenshots, SaveTo::Chosen(std::path::PathBuf::from("Screenshots")));
    }

    #[test]
    fn a_missing_chosen_folder_is_reported_and_never_made() {
        let scratch = ScratchDirectory::new("snap_output_missing");
        let work = SnapWork::Save { png: [1, 2, 3].into(), save_to: SaveTo::Chosen(scratch.path.join("missing")), stem: "x".to_owned() };
        assert!(matches!(serve(SnapRequest { serial: 1, work }).result, SnapResult::Saved(Err(_))));
        assert!(!scratch.path.join("missing").exists());
    }

    #[test]
    fn a_thumbnail_request_scales_the_image() {
        let _apartment = ComApartment::enter_multithreaded();
        let work = SnapWork::Thumbnail { image: image(40, 20), width: 10, height: 5 };
        let SnapResult::Thumbnail(Some(small)) = serve(SnapRequest { serial: 3, work }).result else { panic!("no thumbnail") };
        assert_eq!((small.width(), small.height()), (10, 5));
    }

    #[test]
    fn a_history_master_is_written_beside_the_store_fitting_768_by_480() {
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("snap_output_master");
        let id = EntryId::from_parts(1_794_560_400, 9, 1).expect("in range");
        let side = |png: &[u8], at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
        for ((width, height), rev, expected) in [((1920, 1080), 0, (768, 432)), ((40, 20), 2, (40, 20))] {
            let work = SnapWork::HistoryMaster { image: image(width, height), id: id.clone(), rev, folder: scratch.path.clone() };
            assert_eq!(serve(SnapRequest { serial: 4, work }).result, SnapResult::HistoryMaster);
            let png = std::fs::read(master_path(&scratch.path, &id, rev)).expect("written");
            assert_eq!((side(&png, 16), side(&png, 20)), expected, "the PNG header's size");
        }
    }

    #[test]
    fn the_file_words_come_from_the_catalog_in_each_language() {
        let english = Catalog::english();
        assert!(stem_now(english, FileKind::Still).starts_with("Screenshot 20"));
        assert!(stem_now(english, FileKind::Recording).starts_with("Screen Recording 20"));
        assert_eq!(recordings_folder_name(english), "Screen Recordings");
        let french = Catalog::bundled("fr").expect("French is bundled");
        assert!(stem_now(french, FileKind::Still).starts_with("Capture d'\u{e9}cran 20"));
        assert!(stem_now(french, FileKind::Recording).starts_with("Enregistrement d'\u{e9}cran 20"));
    }

    #[test]
    fn the_local_time_becomes_the_file_stamp() {
        let time = LocalTime { hour: 1, minute: 30, second: 5, day: 25, month: 10, day_of_week: 0, year: 2026 };
        let stamp = stamp_of(&time);
        assert_eq!((stamp.year, stamp.month, stamp.day, stamp.hour, stamp.minute, stamp.second), (2026, 10, 25, 1, 30, 5));
    }
}
