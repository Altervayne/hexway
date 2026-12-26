//! What the panel asks to see, on its way: the store's worker reads it, and a
//! second worker makes the pictures and looks for the files. Decoding a large
//! image and waiting for a drive are the slow parts, so a pick never waits
//! for them. That worker starts with the first ask.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

// -- Crate Imports --
use super::content_reader::{Look, LookAsk, LookRead};
use super::history_keeper::HistoryKeeper;
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};

const WORKER_NAME: &str = "hexboard-look";

/// An ask for the store's worker, with where what it reads goes.
pub(super) struct LookOrder {
    ask: LookAsk,
    hand_on: Box<dyn Fn(LookRead) -> bool + Send>,
}

impl LookOrder {
    /// Read it on the store's worker and hand it on.
    pub(super) fn serve(self, keeper: &mut HistoryKeeper) {
        (self.hand_on)(keeper.look(self.ask));
    }
}

/// Turns what was read into what shows.
pub(super) type MakeLook = Arc<dyn Fn(LookRead) -> Look + Send + Sync>;

/// The panel's looks: one preview and one batch of thumbnails at a time.
pub(super) struct Looks {
    notify: Arc<dyn Fn() + Send + Sync>,
    make: MakeLook,
    worker: Option<RequestWorker<LookRead>>,
    answers: OutcomeQueue<Look>,
    /// A preview, and thumbnails, are on their way.
    awaited: (bool, bool),
    /// The worker did not start; it is not tried again.
    refused: bool,
}

impl Looks {
    /// `make` turns what was read into what shows; each calls `notify`.
    pub(super) fn new(notify: Arc<dyn Fn() + Send + Sync>, make: MakeLook) -> Looks {
        Looks { notify, make, worker: None, answers: outcome_queue(), awaited: (false, false), refused: false }
    }

    /// Whether the thumbnails asked for last are still on their way.
    pub(super) fn awaits_thumbs(&self) -> bool {
        self.awaited.1
    }

    /// What the store's worker is to be asked for `ask`; `None` while one of
    /// its sort is on its way, or when there is nothing to read.
    pub(super) fn order(&mut self, ask: LookAsk) -> Option<LookOrder> {
        if self.worker.as_ref().is_some_and(RequestWorker::has_ended) {
            (self.worker, self.awaited) = (None, (false, false));
        }
        let taken = match &ask {
            LookAsk::Preview { .. } => self.awaited.0,
            LookAsk::Thumbs { ids, .. } => self.awaited.1 || ids.is_empty(),
        };
        if taken || !self.start() {
            return None;
        }
        match ask {
            LookAsk::Preview { .. } => self.awaited.0 = true,
            LookAsk::Thumbs { .. } => self.awaited.1 = true,
        }
        let hand_on = Box::new(self.worker.as_ref()?.requester());
        Some(LookOrder { ask, hand_on })
    }

    fn start(&mut self) -> bool {
        if self.worker.is_none() && !self.refused {
            let (notify, make) = (Arc::clone(&self.notify), Arc::clone(&self.make));
            // The pictures are WIC's, which wants this apartment.
            let started = RequestWorker::spawn_multithreaded(
                WORKER_NAME,
                ServeOrder::InOrderPromptly,
                Arc::clone(&self.answers),
                move || notify(),
                move |read, _: &AtomicBool| make(read),
            );
            match started {
                Ok(worker) => self.worker = Some(worker),
                Err(error) => {
                    eprintln!("hexway: the clipboard history shows no previews: {error}");
                    self.refused = true;
                }
            }
        }
        self.worker.is_some()
    }

    /// What was made since the last take.
    pub(super) fn take(&mut self) -> Vec<Look> {
        let looks = take_outcomes(&self.answers);
        for look in &looks {
            match look {
                Look::Preview { .. } => self.awaited.0 = false,
                Look::Thumbs { .. } => self.awaited.1 = false,
            }
        }
        looks
    }

    /// Ask its worker to stop, without waiting.
    pub(super) fn signal_stop(&self) {
        self.worker.iter().for_each(RequestWorker::signal_stop);
    }
}
