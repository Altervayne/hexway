//! The history's thumbnail worker: one thread, in the multithreaded
//! apartment for WIC and Media Foundation, that decodes each thumbnail to
//! the exact device size of the box it fills, so it draws one pixel to one
//! pixel. The newest ask is served first, so the rows on screen now come
//! before the ones scrolled past; an ask from an epoch the UI thread has
//! since ended is answered at once with nothing. A still decodes its master,
//! else the image the history kept or its file, capped at
//! `CAPTURE_MOST_BYTES`; a changed still decodes its file as it is now. A
//! recording with no master has one made from its file's first frame,
//! written beside the store, and the frame size and length its entry lacks
//! come back with the answer for the writer. A file that will not give a
//! picture answers with none, which the view shows as a placeholder; a
//! first frame that cannot be read is said once per run, with no name.
//! Dropping the worker stops it within the stop deadline.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

// -- Crate Imports --
use super::thumb_source::{FactsWanted, ThumbKey, ThumbSource};
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::config::module_history::{EntryUpdate, MASTER_BOX, fit_within, write_master};
use crate::platform::{
    FirstFrame, ImagePixels, PictureFit, decode_capture_png, decode_picture, encode_image, first_frame, scale_image,
};

const WORKER_NAME: &str = "modules-history-thumbs";
/// The largest capture file a thumbnail is decoded from.
pub(in crate::app) const CAPTURE_MOST_BYTES: u64 = 64 * 1024 * 1024;

/// One thumbnail to make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct ThumbRequest {
    pub(in crate::app) key: ThumbKey,
    /// The epoch it was asked in.
    pub(in crate::app) epoch: u64,
    pub(in crate::app) source: ThumbSource,
    /// The folder of the entry's store, where a recording's master goes.
    pub(in crate::app) folder: PathBuf,
}

/// A thumbnail made, or not.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::app) struct ThumbAnswer {
    pub(in crate::app) key: ThumbKey,
    pub(in crate::app) epoch: u64,
    /// The pixels at the key's size; `None` for a placeholder, or for an
    /// ask whose epoch had ended.
    pub(in crate::app) pixels: Option<ImagePixels>,
    /// The frame size and length a recording's entry lacked, read from its
    /// file, for the writer.
    pub(in crate::app) facts: Option<EntryUpdate>,
    /// A recording's master was written for it: the UI thread checks the
    /// file was not found missing or changed meanwhile.
    pub(in crate::app) wrote_master: bool,
}

/// The worker's side of the thread.
pub(super) struct ThumbMaker {
    /// The epoch the UI thread is in.
    epoch: Arc<AtomicU64>,
    /// A first frame that could not be read was said.
    first_frame_said: bool,
}

impl ThumbMaker {
    pub(super) fn new(epoch: Arc<AtomicU64>) -> ThumbMaker {
        ThumbMaker { epoch, first_frame_said: false }
    }

    /// Answer `request`.
    pub(super) fn serve(&mut self, request: ThumbRequest) -> ThumbAnswer {
        let ThumbRequest { key, epoch, source, folder } = request;
        let mut answer = ThumbAnswer { key, epoch, pixels: None, facts: None, wrote_master: false };
        if epoch < self.epoch.load(Ordering::SeqCst) {
            return answer;
        }
        let size = (answer.key.width.max(1), answer.key.height.max(1));
        let pixels = match source {
            ThumbSource::Kept { master, fallback } => decode_kept(&master, size)
                .or_else(|| fallback.and_then(|kept| decode_capture_png(&kept, size, CAPTURE_MOST_BYTES).ok())),
            ThumbSource::CurrentFile(file) => decode_capture_png(&file, size, CAPTURE_MOST_BYTES).ok(),
            ThumbSource::CurrentRecording(file) => self.first_frame_of(&file, size).map(|frame| frame.pixels),
            ThumbSource::Recording { master, file, facts } => match (decode_kept(&master, size), file) {
                (Some(pixels), _) => Some(pixels),
                (None, Some(file)) => self.master_from_file(&mut answer, &folder, &file, facts),
                (None, None) => None,
            },
        };
        answer.pixels = pixels;
        answer
    }

    /// Make the recording's master from `file`'s first frame and write it,
    /// with the facts `wanted` into `answer`; its pixels at the key's size.
    fn master_from_file(&mut self, answer: &mut ThumbAnswer, folder: &Path, file: &Path, wanted: FactsWanted) -> Option<ImagePixels> {
        let frame = self.first_frame_of(file, MASTER_BOX)?;
        let key = &answer.key;
        let size = wanted.size.then_some((frame.width, frame.height));
        answer.facts = EntryUpdate::recording_facts(&key.id, size, frame.duration_ms.filter(|_| wanted.duration));
        let written = encode_image(&frame.pixels).ok().and_then(|png| write_master(folder, &key.id, key.rev, &png).ok());
        answer.wrote_master = written.is_some();
        let key = &answer.key;
        if let Some(pixels) = written.and_then(|master| decode_kept(&master, (key.width, key.height))) {
            return Some(pixels);
        }
        let (width, height) = fit_within((frame.pixels.width(), frame.pixels.height()), (key.width, key.height));
        scale_image(&frame.pixels, width, height).ok()
    }

    /// The first frame of `file` fitting `box_size`; a failure is said once.
    fn first_frame_of(&mut self, file: &Path, box_size: (u32, u32)) -> Option<FirstFrame> {
        match first_frame(file, box_size) {
            Ok(frame) => Some(frame),
            Err(failure) => {
                if !std::mem::replace(&mut self.first_frame_said, true) {
                    eprintln!("hexway: {failure}; that recording shows no thumbnail in the history");
                }
                None
            }
        }
    }
}

/// A master or kept image at `path`, decoded for a box of `size`.
fn decode_kept(path: &Path, size: (u32, u32)) -> Option<ImagePixels> {
    decode_picture(path, size, PictureFit::Contain).ok()
}

/// The running worker.
pub(in crate::app) struct ThumbWorker {
    worker: RequestWorker<ThumbRequest>,
    answers: OutcomeQueue<ThumbAnswer>,
    /// The epoch the UI thread is in, read by the worker before each ask.
    epoch: Arc<AtomicU64>,
}

impl ThumbWorker {
    /// Start the worker in `epoch`; `notify` tells the UI thread an answer
    /// waits.
    pub(in crate::app) fn spawn(epoch: u64, notify: impl Fn() + Send + 'static) -> Result<ThumbWorker, WorkerSpawnError> {
        let answers = outcome_queue();
        let epoch = Arc::new(AtomicU64::new(epoch));
        let mut maker = ThumbMaker::new(Arc::clone(&epoch));
        let worker = RequestWorker::spawn_multithreaded(WORKER_NAME, ServeOrder::NewestFirst, Arc::clone(&answers), notify, move |request, _| {
            maker.serve(request)
        })?;
        Ok(ThumbWorker { worker, answers, epoch })
    }

    /// Hand the worker `request`. Returns false when it has stopped.
    pub(in crate::app) fn ask(&self, request: ThumbRequest) -> bool {
        self.worker.request(request)
    }

    /// Tell the worker the UI thread is in `epoch`: asks from before it are
    /// skipped.
    pub(in crate::app) fn enter_epoch(&self, epoch: u64) {
        self.epoch.store(epoch, Ordering::SeqCst);
    }

    /// Ask the worker to stop at its next chance, without waiting.
    pub(in crate::app) fn signal_stop(&self) {
        self.worker.signal_stop();
    }

    /// Whether the worker's thread has ended, so dropping it waits for
    /// nothing.
    pub(in crate::app) fn has_ended(&self) -> bool {
        self.worker.has_ended()
    }

    /// Wait for the worker until `deadline`. Returns whether it stopped.
    pub(in crate::app) fn finish_by(&mut self, deadline: Instant) -> bool {
        self.worker.finish_by(deadline)
    }

    /// Every answer waiting, oldest first.
    pub(in crate::app) fn answers(&self) -> Vec<ThumbAnswer> {
        take_outcomes(&self.answers)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ThumbMaker, ThumbRequest};
    use crate::app::module_history::thumb_source::{FactsWanted, ThumbKey, ThumbSource};
    use crate::config::module_history::{EntryId, HistoryModule, master_path, write_master};
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::{ComApartment, ImagePixels, encode_image};
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let image = ImagePixels::new(width, height, [30, 60, 90, 255].repeat((width * height) as usize)).expect("pixels");
        encode_image(&image).expect("encoded")
    }

    fn key(size: (u32, u32), current: bool) -> ThumbKey {
        let id = EntryId::from_parts(1_794_560_400, 7, 1).expect("in range");
        ThumbKey { module: HistoryModule::Hexsnap, id, rev: 0, width: size.0, height: size.1, current, reaches_file: true }
    }

    fn served(maker: &mut ThumbMaker, key: ThumbKey, epoch: u64, source: ThumbSource, folder: &std::path::Path) -> Option<(u32, u32)> {
        let answer = maker.serve(ThumbRequest { key, epoch, source, folder: folder.to_owned() });
        answer.pixels.map(|pixels| (pixels.width(), pixels.height()))
    }

    #[test]
    fn a_still_is_decoded_to_its_box_from_its_master_else_its_fallback_else_nothing() {
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("module_history_thumbs_still");
        let mut maker = ThumbMaker::new(Arc::new(AtomicU64::new(0)));
        let id = key((0, 0), false).id;
        let master = master_path(&scratch.path, &id, 0);
        let fallback = scratch.write("Screenshot.png", &png(400, 200));
        let source = |fallback| ThumbSource::Kept { master: master.clone(), fallback };
        assert_eq!(served(&mut maker, key((64, 40), false), 0, source(Some(fallback.clone())), &scratch.path), Some((64, 32)), "from the file");
        write_master(&scratch.path, &id, 0, &png(80, 80)).expect("written");
        assert_eq!(served(&mut maker, key((64, 40), false), 0, source(None), &scratch.path), Some((40, 40)), "from the master");
        let gone = ThumbSource::CurrentFile(scratch.path.join("gone.png"));
        assert_eq!(served(&mut maker, key((64, 40), true), 0, gone, &scratch.path), None, "a placeholder");
        let current = ThumbSource::CurrentFile(fallback);
        assert_eq!(served(&mut maker, key((192, 120), true), 0, current, &scratch.path), Some((192, 96)), "the file as it is now");
    }

    #[test]
    fn an_ask_from_an_ended_epoch_is_answered_with_nothing_and_a_recording_with_no_file_waits() {
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("module_history_thumbs_epoch");
        let id = key((0, 0), false).id;
        write_master(&scratch.path, &id, 0, &png(80, 80)).expect("written");
        let master = master_path(&scratch.path, &id, 0);
        let mut maker = ThumbMaker::new(Arc::new(AtomicU64::new(3)));
        let kept = ThumbSource::Kept { master: master.clone(), fallback: None };
        assert_eq!(served(&mut maker, key((64, 40), false), 2, kept.clone(), &scratch.path), None, "late: skipped");
        assert_eq!(served(&mut maker, key((64, 40), false), 3, kept, &scratch.path), Some((40, 40)));
        let facts = FactsWanted { size: true, duration: true };
        let unopened = ThumbSource::Recording { master: scratch.path.join("none.png"), file: None, facts };
        let answer = maker.serve(ThumbRequest { key: key((64, 40), false), epoch: 3, source: unopened, folder: scratch.path.clone() });
        assert_eq!((answer.pixels, answer.facts), (None, None), "no master and a file not checked: nothing opened");
        let broken = scratch.write("Screen Recording.mp4", b"not a recording");
        let source = ThumbSource::Recording { master: scratch.path.join("none.png"), file: Some(broken), facts };
        let answer = maker.serve(ThumbRequest { key: key((64, 40), false), epoch: 3, source, folder: scratch.path.clone() });
        assert_eq!((answer.pixels, answer.facts), (None, None), "a file that will not open: a placeholder");
        assert!(maker.first_frame_said, "said once");
    }
}
