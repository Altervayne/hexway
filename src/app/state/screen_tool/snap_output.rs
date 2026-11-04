//! What becomes of a capture once it is cut: the snap output worker encodes
//! it as a PNG, saves that to the Screenshots folder or the person's chosen
//! one, and scales thumbnails. It runs in the multithreaded apartment, off
//! the UI thread, and queues each outcome for it; the signal is a pending
//! event, so an answer is never dropped. An outcome names the session it
//! answers by serial, so one for a closed session is dropped by the caller.
//! The PNG comes back with the outcome so the UI thread can put the same
//! bytes on the clipboard, saved or not.

// -- Std Imports --
use std::path::PathBuf;
use std::time::SystemTime;

// -- Crate Imports --
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::locale::{Catalog, TextKey};
use super::snap_save::{SaveFailure, save_file};
use crate::platform::{
    ImagePixels, LocalTime, SystemEvent, WorkerPoster, current_local_time, default_screenshots_folder, encode_image,
    free_space, scale_image,
};
use crate::screen_tools::{FileKind, StampTime, file_stem};

const SCREENSHOT_WORD: TextKey = TextKey::new("snap_file.screenshot");
const RECORDING_WORD: TextKey = TextKey::new("snap_file.recording");
const RECORDINGS_FOLDER: TextKey = TextKey::new("snap_file.recordings_folder");

/// Where a still is saved.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "no capture is saved yet"))]
pub(super) enum SaveTo {
    /// The Screenshots folder, which the platform makes when it is missing.
    Screenshots,
    /// The person's chosen folder, which is never made.
    Chosen(PathBuf),
}

/// One job for the worker.
#[cfg_attr(not(test), expect(dead_code, reason = "no capture is saved yet"))]
pub(super) enum SnapWork {
    /// Encode the image; and save it when `save_to` names a place.
    Save { image: ImagePixels, save_to: Option<SaveTo>, stem: String },
    /// Scale the image to `width` by `height`.
    Thumbnail { image: ImagePixels, width: u32, height: u32 },
}

/// A job and the session that asked for it.
#[cfg_attr(not(test), expect(dead_code, reason = "no capture is saved yet"))]
pub(super) struct SnapRequest {
    pub(super) serial: u64,
    pub(super) work: SnapWork,
}

/// What a job came to.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "no capture is saved yet"))]
pub(super) enum SnapResult {
    /// The PNG, and how saving it went when it was asked for.
    Encoded { png: Vec<u8>, saved: Option<Result<PathBuf, SaveFailure>> },
    /// The image could not be encoded.
    NotEncoded,
    /// The scaled image, when it could be made.
    Thumbnail(Option<ImagePixels>),
}

/// The answer to one request.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "no capture is saved yet"))]
pub(super) struct SnapOutcome {
    pub(super) serial: u64,
    pub(super) result: SnapResult,
}

/// The running worker and what it queued.
#[expect(dead_code, reason = "the worker needs a window to wake, which no test has")]
pub(super) struct SnapOutput {
    worker: RequestWorker<SnapRequest>,
    outcomes: OutcomeQueue<SnapOutcome>,
}

#[expect(dead_code, reason = "the worker needs a window to wake, which no test has")]
impl SnapOutput {
    /// Start the worker; each answer wakes the UI thread through `poster`.
    pub(super) fn spawn(poster: WorkerPoster) -> Result<SnapOutput, WorkerSpawnError> {
        let outcomes = outcome_queue();
        let worker = RequestWorker::spawn_multithreaded(
            "snap-output",
            ServeOrder::InOrderPromptly,
            std::sync::Arc::clone(&outcomes),
            move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: the saved capture could not be reported: {error}");
                }
            },
            |request: SnapRequest, _| serve(request),
        )?;
        Ok(SnapOutput { worker, outcomes })
    }

    /// Ask for a job. Returns false when the worker has stopped.
    pub(super) fn request(&self, request: SnapRequest) -> bool {
        self.worker.request(request)
    }

    /// The jobs answered since the last look.
    pub(super) fn answered(&self) -> Vec<SnapOutcome> {
        take_outcomes(&self.outcomes)
    }
}

fn serve(request: SnapRequest) -> SnapOutcome {
    let result = match request.work {
        SnapWork::Save { image, save_to, stem } => match encode_image(&image) {
            Ok(png) => {
                let saved = save_to.map(|place| save_png(place, &stem, &png));
                SnapResult::Encoded { png, saved }
            }
            Err(error) => {
                eprintln!("hexway: a capture could not be encoded as a PNG ({error:?})");
                SnapResult::NotEncoded
            }
        },
        SnapWork::Thumbnail { image, width, height } => SnapResult::Thumbnail(scale_image(&image, width, height).ok()),
    };
    SnapOutcome { serial: request.serial, result }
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
#[cfg_attr(not(test), expect(dead_code, reason = "no capture is named yet"))]
pub(super) fn stamp_of(time: &LocalTime) -> StampTime {
    StampTime { year: time.year, month: time.month, day: time.day, hour: time.hour, minute: time.minute, second: time.second }
}

/// The stem a file of `kind` made now is saved under, in the catalog's
/// language.
#[cfg_attr(not(test), expect(dead_code, reason = "no capture is named yet"))]
pub(super) fn stem_now(catalog: &Catalog, kind: FileKind) -> String {
    let word = match kind {
        FileKind::Still => SCREENSHOT_WORD,
        FileKind::Recording => RECORDING_WORD,
    };
    file_stem(catalog.text(word), stamp_of(&current_local_time()))
}

/// The name of the folder recordings go in, inside Videos.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing records the screen yet"))]
pub(super) fn recordings_folder_name(catalog: &Catalog) -> &str {
    catalog.text(RECORDINGS_FOLDER)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SaveTo, SnapRequest, SnapResult, SnapWork, recordings_folder_name, serve, stamp_of, stem_now};
    use crate::config::scratch::ScratchDirectory;
    use crate::locale::Catalog;
    use crate::platform::{ComApartment, ImagePixels, LocalTime};
    use crate::screen_tools::FileKind;

    fn image(width: u32, height: u32) -> ImagePixels {
        ImagePixels::new(width, height, [30, 60, 90, 255].repeat(width as usize * height as usize)).unwrap()
    }

    #[test]
    fn a_save_request_encodes_the_image_and_saves_it_where_it_was_told() {
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("snap_output_save");
        let work = SnapWork::Save {
            image: image(5, 4),
            save_to: Some(SaveTo::Chosen(scratch.path.clone())),
            stem: "Screenshot 2026-11-04 145203".to_owned(),
        };
        let outcome = serve(SnapRequest { serial: 9, work });
        assert_eq!(outcome.serial, 9);
        let SnapResult::Encoded { png, saved } = outcome.result else { panic!("not encoded") };
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let path = saved.expect("asked to save").expect("saved");
        assert_eq!(path, scratch.path.join("Screenshot 2026-11-04 145203.png"));
        assert_eq!(std::fs::read(path).unwrap(), png);
    }

    #[test]
    fn the_default_folder_is_not_a_chosen_one() {
        // Never served here: that would make a folder in the real Pictures.
        assert_ne!(SaveTo::Screenshots, SaveTo::Chosen(std::path::PathBuf::from("Screenshots")));
    }

    #[test]
    fn a_request_to_copy_only_saves_nothing() {
        let _apartment = ComApartment::enter_multithreaded();
        let work = SnapWork::Save { image: image(2, 2), save_to: None, stem: "unused".to_owned() };
        let outcome = serve(SnapRequest { serial: 1, work });
        assert!(matches!(outcome.result, SnapResult::Encoded { saved: None, .. }));
    }

    #[test]
    fn a_missing_chosen_folder_is_reported_and_the_png_is_still_returned() {
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("snap_output_missing");
        let work = SnapWork::Save {
            image: image(2, 2),
            save_to: Some(SaveTo::Chosen(scratch.path.join("missing"))),
            stem: "x".to_owned(),
        };
        let SnapResult::Encoded { png, saved } = serve(SnapRequest { serial: 1, work }).result else { panic!("not encoded") };
        assert!(!png.is_empty());
        assert!(matches!(saved, Some(Err(_))));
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
