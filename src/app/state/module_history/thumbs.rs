//! The history's thumbnails on the UI thread. A view that shows entries
//! asks for the pictures of the ones on screen, each with its box's device
//! pixels, and draws each under the key it is handed back, one pixel to one
//! pixel; a key the device does not hold yet draws as loading, and one
//! marked failed draws the placeholder. Only what is not asked already and
//! not on the device goes to the worker, which starts at the first ask. A
//! filter, a new scale or the view opened again starts a new epoch, so
//! answers for what was asked before are dropped. An entry whose file was
//! not checked yet in this run draws as loading, never as its master, so a
//! view opened for the first time asks for the read of its on-screen
//! entries, then for their thumbnails once that answer is in. Answers are
//! taken with the history's other work results: pixels go up to the device
//! (at most `RESIDENT_MOST` stay there, the least recently used dropped), a
//! picture that will not come is marked failed and not asked again in the
//! epoch, a recording's facts go to the writer once, and a recording master
//! made for a file found missing or changed meanwhile is deleted at once.
//! Closing the views drops every thumbnail from the device and stops the
//! worker within the stop deadline.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::ModuleHistoryApp;
use crate::app::module_history::{ThumbBook, ThumbKey, ThumbPlan, ThumbRequest, ThumbWorker, WriterCommand, thumb_source};
use crate::app::workers::WorkerSpawnError;
use crate::config::module_history::{BurnEvent, EntryId, FileState};
use crate::platform::{SystemEvent, WorkerPoster};

/// How an entry's thumbnail draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum ThumbShown {
    /// The image under this key, drawn as loading while the device does
    /// not hold it, and as the placeholder once marked failed.
    Image(u64),
    /// Loading: its file is not checked yet, or it is not listed yet.
    Loading,
    /// No picture.
    Placeholder,
}

/// The thumbnails' worker and book.
#[derive(Default)]
pub(super) struct HistoryThumbs {
    worker: Option<ThumbWorker>,
    /// Workers told to stop that may still be ending: dropped once their
    /// thread has, or at the stop deadline when the app quits.
    retired: Vec<ThumbWorker>,
    book: ThumbBook,
    /// The worker could not start, or stopped: said once.
    lost_said: bool,
}

impl AppState {
    /// Ask for the thumbnails of `wanted`, each entry on screen with the
    /// device pixels of its box, and hand back how each one draws. An entry
    /// whose file was not checked yet in this run draws as loading: the
    /// view asks for the read of its on-screen entries first, and asks
    /// again once that answer is in. The keys asked are the round the device
    /// keeps whole, however many a big window shows.
    pub(in crate::app::state) fn request_history_thumbs(&mut self, wanted: &[(EntryId, (u32, u32))]) -> Vec<ThumbShown> {
        let poster = self.host.handle().worker_poster();
        let (device, history) = (&self.render_device, &mut self.module_history);
        let mut shown = Vec::with_capacity(wanted.len());
        history.thumbs.book.begin_round();
        for (id, size) in wanted {
            let (request, image) = match history.thumb_request(id, *size) {
                Ok(asked) => asked,
                Err(drawn) => {
                    shown.push(drawn);
                    continue;
                }
            };
            if history.thumbs.book.ask(image, device.holds_image(image)) {
                history.ask_thumb(request, image, poster);
            }
            shown.push(ThumbShown::Image(image));
        }
        shown
    }

    /// Start a new epoch of thumbnails: the view filtered, changed scale or
    /// opened again, so what was asked before is no longer wanted.
    pub(in crate::app::state) fn renew_history_thumbs(&mut self) {
        let thumbs = &mut self.module_history.thumbs;
        let epoch = thumbs.book.new_epoch();
        if let Some(worker) = &thumbs.worker {
            worker.enter_epoch(epoch);
        }
    }

    /// The views that show thumbnails are closed: drop them all from the
    /// device and tell the worker to stop. The UI thread never waits for
    /// it: it ends on its own and is let go once it has, and the app waits
    /// for what is left, up to the stop deadline, as it quits.
    pub(in crate::app::state) fn close_history_thumbs(&mut self) {
        let thumbs = &mut self.module_history.thumbs;
        let dropped = thumbs.book.close();
        if let Some(worker) = thumbs.worker.take() {
            worker.signal_stop();
            thumbs.retired.push(worker);
        }
        thumbs.retired.retain(|worker| !worker.has_ended());
        if !self.render_device_lost {
            self.render_device.drop_images(&dropped);
        }
    }

    /// Take the thumbnail worker's answers. Returns whether there were any.
    pub(in crate::app::state) fn drain_history_thumbs(&mut self) -> bool {
        let answers = self.module_history.thumbs.worker.as_ref().map(ThumbWorker::answers).unwrap_or_default();
        let any = !answers.is_empty();
        for answer in answers {
            let image = answer.key.image_key();
            let history = &mut self.module_history;
            let taken = history.thumbs.book.answered(image, answer.epoch);
            // The file may have been found missing or changed while its
            // master was made: that master goes, and nothing of it is kept.
            let moved_on = history.known.state_of(&answer.key.id).filter(|state| matches!(state, FileState::Missing | FileState::Changed { .. }));
            if let Some(state) = moved_on.filter(|_| answer.wrote_master) {
                let event = BurnEvent::Checked { state: state.clone(), rev: answer.key.rev };
                history.send(WriterCommand::Burn(answer.key.id.clone(), event));
                continue;
            }
            if let Some(update) = answer.facts.filter(|update| history.thumbs.book.first_facts(&update.id)) {
                history.send(WriterCommand::Facts(update));
            }
            if !taken || self.render_device_lost {
                continue;
            }
            let uploaded = answer.pixels.is_some_and(|pixels| self.render_device.upload_image(image, &pixels).is_ok());
            if uploaded {
                let dropped = self.module_history.thumbs.book.keep(image);
                self.render_device.drop_images(&dropped);
            } else {
                self.module_history.thumbs.book.fail(image);
                self.render_device.mark_image_failed(image);
            }
        }
        any
    }
}

impl HistoryThumbs {
    /// Ask the worker to stop, without waiting; the retired ones were.
    pub(super) fn signal_stop(&self) {
        if let Some(worker) = &self.worker {
            worker.signal_stop();
        }
    }

    /// Wait for the worker and every one retired until `deadline`. Returns
    /// whether each stopped.
    pub(super) fn finish_by(&mut self, deadline: Instant) -> bool {
        let mut stopped = true;
        for worker in self.worker.iter_mut().chain(self.retired.iter_mut()) {
            stopped &= worker.finish_by(deadline);
        }
        stopped
    }
}

impl ModuleHistoryApp {
    /// The request for entry `id`'s thumbnail in a box of `size` device
    /// pixels, with the key it draws under; else how it draws without one.
    fn thumb_request(&self, id: &EntryId, size: (u32, u32)) -> Result<(ThumbRequest, u64), ThumbShown> {
        let entry = self.known.entry(id).ok_or(ThumbShown::Loading)?;
        let folder = self.folders.as_ref().ok_or(ThumbShown::Placeholder)?.of(entry.kind().module());
        let source = match thumb_source(folder, entry, self.known.state_of(id)) {
            ThumbPlan::Make(source) => source,
            ThumbPlan::AwaitCheck => return Err(ThumbShown::Loading),
            ThumbPlan::Placeholder => return Err(ThumbShown::Placeholder),
        };
        let key = ThumbKey::of(entry, &source, size);
        let image = key.image_key();
        let epoch = self.thumbs.book.epoch();
        Ok((ThumbRequest { key, epoch, source, folder: folder.to_path_buf() }, image))
    }

    /// Hand `request` for `image` to the worker, started first if it does
    /// not run; one that cannot take it leaves the key free to be asked
    /// again.
    fn ask_thumb(&mut self, request: ThumbRequest, image: u64, poster: WorkerPoster) {
        let epoch = request.epoch;
        if self.thumbs.worker.is_none() {
            let notify = move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: a history thumbnail could not be reported: {error}");
                }
            };
            match ThumbWorker::spawn(epoch, notify) {
                Ok(worker) => self.thumbs.worker = Some(worker),
                Err(error) => self.say_thumbs_lost(Some(error)),
            }
        }
        if self.thumbs.worker.as_ref().is_some_and(|worker| worker.ask(request)) {
            return;
        }
        if self.thumbs.worker.take().is_some() {
            self.say_thumbs_lost(None);
        }
        self.thumbs.book.answered(image, epoch);
    }

    /// Say once that the thumbnail worker could not start, with why, or
    /// stopped.
    fn say_thumbs_lost(&mut self, refused: Option<WorkerSpawnError>) {
        if std::mem::replace(&mut self.thumbs.lost_said, true) {
            return;
        }
        match refused {
            Some(error) => eprintln!("hexway: {error}; history thumbnails show their placeholder until it starts"),
            None => eprintln!("hexway: the history thumbnail worker stopped; a new one starts at the next ask"),
        }
    }
}
