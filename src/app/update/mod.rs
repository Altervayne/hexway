//! Hexway's own update, off the UI thread: the worker that asks for the
//! newest version, downloads its Setup, holds it and starts it, on what the
//! person's acts and the clock ask of it (`state::update_work`). It says what
//! came of each request and decides nothing about when. Nothing about the
//! person or the PC is sent, and nothing of an answer is written to a log.

// Submodules.
mod ask;
mod fetch;
mod folder;
mod pace;
mod reach;
mod settle;
mod source;
mod start;
#[cfg(test)]
mod update_harness;

// -- Std Imports --
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

// -- Crate Imports --
use super::request_worker::{OutcomeQueue, RequestWorker, ServeOrder};
use super::workers::WorkerSpawnError;
use crate::config::{UpdateNotice, UpdateRecord, UpdateVersion, change_update_record};
use crate::platform::{ConnectionNow, wait_for_process_end};
use crate::ui::{CheckFailure, UpdateFailure};
use ask::Offer;
use fetch::HeldUpdate;
use reach::Reach;

pub(in crate::app) use folder::clear_update_folder;
pub(in crate::app) use pace::CHECK_LIMIT;
pub(in crate::app) use settle::{Begun, Told};
pub(in crate::app) use source::{download_page, update_source};

/// The waits for another writer of `update.ini`, try by try.
const RECORD_PAUSES: [Duration; 8] = [Duration::from_millis(100); 8];
/// How often a running Setup is looked at, so a quit waits no longer.
const WATCH_SLICE: Duration = Duration::from_millis(250);

/// What a download shares with the UI thread while it runs.
#[derive(Debug, Default)]
pub(in crate::app) struct DownloadLink {
    pub(in crate::app) received: AtomicU64,
    /// The person gave it up.
    pub(in crate::app) cancelled: AtomicBool,
}

impl DownloadLink {
    pub(in crate::app) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

/// What is asked of the worker.
#[derive(Debug)]
pub(in crate::app) enum UpdateRequest {
    /// Read what earlier runs left, once.
    Begin,
    /// Ask for the newest version; one nobody asked for (`by_hand` off) first
    /// looks whether the internet is there.
    Check { by_hand: bool },
    /// Look at the connection, for what the card says of its cost.
    Connection,
    Download { notice: Box<UpdateNotice>, link: Arc<DownloadLink> },
    /// Start the Setup held for this version.
    Start(UpdateVersion),
    /// Wait for the Setup that runs as this process.
    Watch(u32),
    /// Remove what an earlier update left, if no Setup runs.
    Clear,
    Skip(UpdateVersion),
}

/// What came of a request.
#[derive(Debug)]
pub(in crate::app) enum UpdateOutcome {
    Begun(Begun),
    /// Nobody asked, and there is no internet: not a failure.
    NoInternet,
    /// The version offered, if one is newer.
    Checked { offer: Result<Option<UpdateNotice>, CheckFailure>, metered: Option<bool> },
    Connection(Option<ConnectionNow>),
    /// Setup is held, or why it is not; `None` when it was given up.
    Downloaded { link: Arc<DownloadLink>, end: Option<Result<(), UpdateFailure>> },
    /// The process Setup runs as.
    Started(Result<u32, UpdateFailure>),
    /// Setup ended, and this Hexway still runs.
    SetupEnded,
    /// Whether nothing is left to clear, and what a Setup that was still open
    /// at the start came to.
    Cleared { nothing_left: bool, told: Option<Told> },
    /// Nothing to say.
    Done,
}

/// The update worker.
pub(in crate::app) type UpdateWorker = RequestWorker<UpdateRequest>;

/// Start the worker for the `running` version, looking at `source`.
pub(in crate::app) fn spawn_update_worker(
    source: &'static str,
    running: UpdateVersion,
    outcomes: OutcomeQueue<UpdateOutcome>,
    notify: impl Fn() + Clone + Send + 'static,
) -> Result<UpdateWorker, WorkerSpawnError> {
    let progress = notify.clone();
    let make = move || {
        let mut updater = Updater::new(Reach::system(source), Places::system(), running);
        move |request: UpdateRequest, stop: &AtomicBool| updater.serve(request, stop, &progress)
    };
    RequestWorker::spawn_multithreaded_with("update", ServeOrder::InOrderPromptly, outcomes, notify, make)
}

/// Where the update's files are. One Windows does not name is `None`.
struct Places {
    record: Option<PathBuf>,
    /// The folder Setup waits in.
    update: Option<PathBuf>,
    /// The folder this Hexway is installed in.
    install: Option<PathBuf>,
}

/// The worker's own state.
struct Updater {
    reach: Reach,
    places: Places,
    running: UpdateVersion,
    /// The releases offered in this run, with the signed words of each.
    offers: Vec<Offer>,
    /// The Setup downloaded, held from its check until Hexway ends.
    held: Option<HeldUpdate>,
    /// What became of an earlier run's update was looked at.
    settled: bool,
}

impl Updater {
    fn new(reach: Reach, places: Places, running: UpdateVersion) -> Updater {
        Updater { reach, places, running, offers: Vec::new(), held: None, settled: false }
    }

    fn serve(&mut self, request: UpdateRequest, stop: &AtomicBool, progress: &dyn Fn()) -> UpdateOutcome {
        match request {
            UpdateRequest::Begin => UpdateOutcome::Begun(self.begin()),
            UpdateRequest::Check { by_hand } => {
                let connection = (self.reach.connection)();
                if !by_hand && connection.is_some_and(|connection| !connection.internet) {
                    return UpdateOutcome::NoInternet;
                }
                let offer = self.ask(stop, SystemTime::now());
                UpdateOutcome::Checked { offer, metered: connection.map(|connection| connection.metered) }
            }
            UpdateRequest::Connection => UpdateOutcome::Connection((self.reach.connection)()),
            UpdateRequest::Download { notice, link } => {
                let end = self.download(&notice, &link, stop, progress);
                UpdateOutcome::Downloaded { link, end }
            }
            UpdateRequest::Start(version) => UpdateOutcome::Started(self.start(version)),
            UpdateRequest::Watch(process) => {
                while !wait_for_process_end(process, WATCH_SLICE) {
                    if stop.load(Ordering::Relaxed) {
                        return UpdateOutcome::Done;
                    }
                }
                self.forget_under_way();
                UpdateOutcome::SetupEnded
            }
            UpdateRequest::Clear => {
                let (nothing_left, told) = self.clear();
                UpdateOutcome::Cleared { nothing_left, told }
            }
            UpdateRequest::Skip(version) => {
                self.note("skip", |record| record.skipped = Some(version));
                UpdateOutcome::Done
            }
        }
    }

    /// Apply `change` to `update.ini`, waiting a moment for another writer.
    /// Returns whether it was written; `what` names it for the error stream.
    fn note(&self, what: &str, change: impl Fn(&mut UpdateRecord)) -> bool {
        let Some(path) = &self.places.record else {
            return false;
        };
        let mut pauses = RECORD_PAUSES.iter();
        loop {
            match (change_update_record(path, &change), pauses.next()) {
                (Ok(()), _) => return true,
                (Err(_), Some(pause)) => std::thread::sleep(*pause),
                (Err(reason), None) => {
                    eprintln!("hexway: the update's {what} was not written in update.ini: {reason}");
                    return false;
                }
            }
        }
    }
}
