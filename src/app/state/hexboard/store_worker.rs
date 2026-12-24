//! The worker that keeps the clipboard history: every read and write of the
//! store, every PNG and every seal is made on it, never on the UI thread. It
//! takes one batch of captures at a time, so those waiting stay in the
//! watch's bounded queue. Each answer carries the list as it is by then and
//! when the index is due. Told to stop, it writes the index before anything
//! else and after each copy it was already given.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::copy_writer::{NotReady, Unsealed};
use super::history_clock::Moment;
use super::history_keeper::{HistoryKeeper, Terms};
use super::history_model::HistoryModel;
use super::standing_rules::StandingRules;
use crate::app::quit_bound::StopBudget;
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::hexboard::Limits;
use crate::platform::{Capture, WatchRules};

const WORKER_NAME: &str = "hexboard-store";

enum StoreRequest {
    /// Read the list.
    Load,
    /// Take the right to record; the answer names `serial`.
    Record {
        serial: u64,
        at: Moment,
    },
    /// Recording stopped.
    Rest {
        at: Moment,
    },
    Ingest {
        captures: Vec<Capture>,
        /// The span of recording they were made in.
        span: u64,
        limits: Limits,
        at: Moment,
    },
    /// Read the content of `id`, or its text alone when `plain`, unless
    /// `until` has passed; the answer names `serial`.
    Unseal {
        serial: u64,
        id: u64,
        plain: bool,
        until: Instant,
    },
    /// The item `id` was put back on the clipboard.
    Used {
        id: u64,
        at: Moment,
    },
    /// Write what the index does not hold yet, then tell `done`.
    Save {
        at: Moment,
        done: Option<Sender<()>>,
    },
}

struct StoreAnswer {
    /// Whether the right to record is held, and for which ask.
    right: Option<(u64, bool)>,
    /// A batch of captures was taken in.
    ingested: bool,
    unsealed: Option<UnsealAnswer>,
    model: Arc<HistoryModel>,
    save_in: Option<Duration>,
}

/// The content asked for by the ask of that number.
pub(super) type UnsealAnswer = (u64, Result<Unsealed, NotReady>);

/// What the answers since the last look came to.
#[derive(Default)]
pub(super) struct StoreNews {
    /// The right to record was given or refused.
    pub(super) right: Option<bool>,
    /// The newest list, with when its index is due.
    pub(super) list: Option<(Arc<HistoryModel>, Option<Duration>)>,
    /// The worker is free for more captures.
    pub(super) free: bool,
    /// The newest content read.
    pub(super) unsealed: Option<UnsealAnswer>,
}

/// How the right to record stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Right {
    None,
    Asked,
    Held,
}

pub(super) struct StoreWorker {
    worker: RequestWorker<StoreRequest>,
    answers: OutcomeQueue<StoreAnswer>,
    /// Set once the process is ending: each change is written at once.
    hurry: Arc<AtomicBool>,
    /// The rules in force, which reach the captures already handed over.
    rules: Arc<StandingRules>,
    right: Right,
    /// The last ask for the right, so an answer to an older one is let go.
    serial: u64,
    busy: bool,
}

impl StoreWorker {
    /// Start the worker on the keeper `open` makes there, and have it read the
    /// list. Each answer calls `notify`.
    pub(super) fn spawn(
        open: impl FnOnce() -> HistoryKeeper + Send + 'static,
        notify: impl Fn() + Send + 'static,
    ) -> Result<StoreWorker, WorkerSpawnError> {
        let answers = outcome_queue();
        let hurry = Arc::new(AtomicBool::new(false));
        let hurried = Arc::clone(&hurry);
        let rules = Arc::new(StandingRules::default());
        let standing = Arc::clone(&rules);
        // The pictures are WIC's, which wants this apartment.
        let worker = RequestWorker::spawn_multithreaded_with(
            WORKER_NAME,
            ServeOrder::InOrderPromptly,
            Arc::clone(&answers),
            notify,
            move || {
                let mut keeper = open();
                move |request, _: &AtomicBool| serve(&mut keeper, request, &standing, &hurried)
            },
        )?;
        worker.request(StoreRequest::Load);
        Ok(StoreWorker { worker, answers, hurry, rules, right: Right::None, serial: 0, busy: false })
    }

    /// Follow `rules`, asking for the right to record under them, or giving it
    /// up when there are none. Returns whether it is held by now.
    pub(super) fn may_record(&mut self, rules: Option<&WatchRules>, at: Moment) -> bool {
        self.rules.set(rules);
        match (rules.is_some(), self.right) {
            (true, Right::None) => {
                self.serial += 1;
                if self.worker.request(StoreRequest::Record { serial: self.serial, at }) {
                    self.right = Right::Asked;
                }
            }
            (false, Right::Asked | Right::Held) => {
                self.worker.request(StoreRequest::Rest { at });
                self.right = Right::None;
            }
            _ => {}
        }
        self.right == Right::Held
    }

    /// Whether a batch of captures is still being taken in.
    pub(super) fn is_busy(&self) -> bool {
        self.busy
    }

    /// Have `captures` kept within `limits`, as far as the rules still allow
    /// them then.
    pub(super) fn ingest(&mut self, captures: Vec<Capture>, limits: Limits, at: Moment) {
        if !captures.is_empty() {
            let span = self.rules.span();
            self.busy = self.worker.request(StoreRequest::Ingest { captures, span, limits, at });
        }
    }

    /// Have the content of `id` read. Returns whether the worker takes it.
    pub(super) fn unseal(&self, serial: u64, id: u64, plain: bool, until: Instant) -> bool {
        self.worker.request(StoreRequest::Unseal { serial, id, plain, until })
    }

    pub(super) fn note_use(&self, id: u64, at: Moment) {
        self.worker.request(StoreRequest::Used { id, at });
    }

    pub(super) fn save(&self, at: Moment) {
        self.worker.request(StoreRequest::Save { at, done: None });
    }

    pub(super) fn news(&mut self) -> StoreNews {
        let mut news = StoreNews::default();
        for answer in take_outcomes(&self.answers) {
            match answer.right {
                Some((serial, held)) if serial == self.serial && self.right == Right::Asked => {
                    self.right = if held { Right::Held } else { Right::None };
                    news.right = Some(held);
                }
                _ => {}
            }
            if answer.ingested {
                self.busy = false;
                news.free = true;
            }
            news.unsealed = answer.unsealed.or(news.unsealed);
            news.list = Some((answer.model, answer.save_in));
        }
        news
    }

    /// Whether its thread came to an end nobody asked for.
    pub(super) fn has_ended(&self) -> bool {
        self.worker.has_ended()
    }

    /// What writes the index as the session ends, waiting `limit` at most: the
    /// copies handed over before are kept first.
    pub(super) fn session_end_save(&self, limit: Duration, clock: fn() -> Moment) -> impl Fn() + 'static + use<> {
        let (hurry, request) = (Arc::clone(&self.hurry), self.worker.requester());
        move || {
            hurry.store(true, Ordering::SeqCst);
            let (done, written) = channel();
            if request(StoreRequest::Save { at: clock(), done: Some(done) }) {
                let _ = written.recv_timeout(limit);
            }
        }
    }

    /// Ask the worker to stop once what it was given is kept and the index
    /// written, without waiting.
    pub(super) fn signal_stop(&self, at: Moment) {
        self.hurry.store(true, Ordering::SeqCst);
        self.save(at);
        self.worker.signal_stop_after_queue();
    }

    /// Wait for it as a writer of what the person made. One still busy then is
    /// left to the process exit: a copy whose file it cut is not kept, and one
    /// the index does not name yet is listed again from its file.
    pub(super) fn finish(&mut self, budget: &mut StopBudget) {
        self.worker.finish_by(budget.writer_deadline(Instant::now()));
    }
}

fn serve(keeper: &mut HistoryKeeper, request: StoreRequest, rules: &StandingRules, hurry: &AtomicBool) -> StoreAnswer {
    let (mut right, mut ingested, mut unsealed) = (None, false, None);
    match request {
        StoreRequest::Load => {}
        StoreRequest::Record { serial, at } => right = Some((serial, keeper.take_right(at))),
        StoreRequest::Rest { at } => keeper.rest(at),
        StoreRequest::Ingest { captures, span, limits, at } => {
            keeper.ingest(captures, &Terms { rules: &|| rules.of_span(span), limits, at, hurry });
            ingested = true;
        }
        StoreRequest::Unseal { serial, id, plain, until } => {
            let late = hurry.load(Ordering::SeqCst) || Instant::now() >= until;
            unsealed = Some((serial, if late { Err(NotReady::Late) } else { keeper.unseal(id, plain) }));
        }
        StoreRequest::Used { id, at } => {
            keeper.note_use(id, at.utc);
            keeper.remodel();
        }
        StoreRequest::Save { at, done } => {
            keeper.settle(at);
            if let Some(done) = done {
                let _ = done.send(());
            }
        }
    }
    StoreAnswer { right, ingested, unsealed, model: keeper.model(), save_in: keeper.save_in() }
}
