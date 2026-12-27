//! The worker that keeps the clipboard history: every read and write of the
//! store, every PNG and every seal is made on it, never on the UI thread. It
//! takes one batch of captures at a time, so those waiting stay in the
//! watch's bounded queue. Each answer carries the list as it is by then and
//! when the index is due. Told to stop, it writes the index before anything
//! else and after each copy it was already given.

// -- Std Imports --
use std::sync::{Arc, Mutex, PoisonError};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::content_reader::{Look, LookAsk, LookRead};
use super::history_clock::Moment;
use super::history_keeper::HistoryKeeper;
use super::history_model::HistoryModel;
use super::look_worker::Looks;
use super::person_acts::{ActOutcome, LeftCopy, PersonAct};
use super::pick_first::{Pick, Picks, Turns, UnsealAnswer};
use super::standing_rules::StandingRules;
use super::store_requests::{StoreAnswer, StoreRequest, serve};
use crate::app::quit_bound::StopBudget;
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::hexboard::Limits;
use crate::platform::{Capture, WatchRules};

const WORKER_NAME: &str = "hexboard-store";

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
    /// What the panel asked to see.
    pub(super) looks: Vec<Look>,
    /// What the person is to hear of their acts, oldest first.
    pub(super) acted: Vec<ActOutcome>,
    /// The newest copy left out for its size.
    pub(super) too_large: Option<LeftCopy>,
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
    /// The limits it was last told, and whether the right was held then.
    told: Option<(Limits, bool)>,
    /// The last ask for the right, so an answer to an older one is let go.
    serial: u64,
    busy: bool,
    picks: Picks<Pick>,
    /// A removal the person may still undo: the end of Hexway does it.
    held: Arc<Mutex<Option<PersonAct>>>,
    /// What the panel asked to see.
    pub(super) looks: Looks,
}

impl StoreWorker {
    /// Start the worker on the keeper `open` makes there, and have it read the
    /// list. Each answer calls `notify`.
    pub(super) fn spawn(
        open: impl FnOnce() -> HistoryKeeper + Send + 'static,
        notify: impl Fn() + Send + Sync + 'static,
    ) -> Result<StoreWorker, WorkerSpawnError> {
        let answers = outcome_queue();
        let notify = Arc::new(notify);
        let looks = Looks::new(notify.clone(), Arc::new(LookRead::made));
        let picks = Picks::default();
        let mut turns = Turns::new(Arc::clone(&picks));
        let hurry = Arc::new(AtomicBool::new(false));
        let hurried = Arc::clone(&hurry);
        let rules = Arc::new(StandingRules::default());
        let standing = Arc::clone(&rules);
        // The pictures are WIC's, which wants this apartment.
        let worker = RequestWorker::spawn_multithreaded_with(
            WORKER_NAME,
            ServeOrder::InOrderPromptly,
            Arc::clone(&answers),
            move || notify(),
            move || {
                let mut keeper = open();
                move |request, _: &AtomicBool| serve(&mut keeper, request, &mut turns, (&standing, &hurried))
            },
        )?;
        worker.request(StoreRequest::Load);
        Ok(StoreWorker { worker, answers, hurry, rules, right: Right::None, told: None, serial: 0, busy: false, picks, held: Arc::default(), looks })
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

    /// Have what `limits` would take out put to the person, when they changed.
    /// The list is read again as the right is given, so it is told then too.
    pub(super) fn follow_limits(&mut self, limits: Limits, at: Moment) {
        let now = Some((limits, self.right == Right::Held));
        if self.told != now && self.worker.request(StoreRequest::Limits { limits, at }) {
            self.told = now;
        }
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

    /// Have the content of `id` read ahead of every look. Returns whether the
    /// worker takes it.
    pub(super) fn unseal(&self, serial: u64, id: u64, plain: bool, until: Instant) -> bool {
        self.picks.lock().unwrap_or_else(PoisonError::into_inner).push_back(Pick { serial, id, plain, until });
        self.worker.request(StoreRequest::Pick)
    }

    /// Have `ask` read for the panel, unless one of its sort is on its way.
    pub(super) fn look(&mut self, ask: LookAsk) {
        if let Some(order) = self.looks.order(ask) {
            self.worker.request(StoreRequest::Look(order));
        }
    }

    pub(super) fn note_use(&self, id: u64, at: Moment) {
        self.worker.request(StoreRequest::Used { id, at });
    }

    /// Do `act`. Returns whether the worker takes it.
    pub(super) fn act(&self, act: PersonAct, at: Moment) -> bool {
        self.worker.request(StoreRequest::Act { act, at })
    }

    /// Keep `act` to be done should Hexway end now; `None` lets it go.
    pub(super) fn hold(&self, act: Option<PersonAct>) {
        *self.held.lock().unwrap_or_else(PoisonError::into_inner) = act;
    }

    pub(super) fn save(&self, at: Moment) {
        self.worker.request(StoreRequest::Save { at, done: None });
    }

    pub(super) fn news(&mut self) -> StoreNews {
        let mut news = StoreNews { looks: self.looks.take(), ..StoreNews::default() };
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
            news.acted.extend(answer.acted);
            news.too_large = answer.too_large.or(news.too_large);
            news.list = Some((answer.model, answer.save_in));
        }
        news
    }

    /// Whether its thread came to an end nobody asked for.
    pub(super) fn has_ended(&self) -> bool {
        self.worker.has_ended()
    }

    /// What writes the index as the session ends, waiting `limit` at most: the
    /// copies handed over before are kept first, and a removal held is done.
    pub(super) fn session_end_save(&self, limit: Duration, clock: fn() -> Moment) -> impl Fn() + 'static + use<> {
        let (hurry, held, request) = (Arc::clone(&self.hurry), Arc::clone(&self.held), self.worker.requester());
        move || {
            hurry.store(true, Ordering::SeqCst);
            let at = clock();
            if let Some(act) = held.lock().unwrap_or_else(PoisonError::into_inner).take() {
                request(StoreRequest::Act { act, at });
            }
            let (done, written) = channel();
            if request(StoreRequest::Save { at, done: Some(done) }) {
                let _ = written.recv_timeout(limit);
            }
        }
    }

    /// Ask the worker to stop once what it was given is kept and the index
    /// written, without waiting.
    pub(super) fn signal_stop(&self, at: Moment) {
        self.hurry.store(true, Ordering::SeqCst);
        if let Some(act) = self.held.lock().unwrap_or_else(PoisonError::into_inner).take() {
            self.act(act, at);
        }
        self.save(at);
        self.worker.signal_stop_after_queue();
        self.looks.signal_stop();
    }

    /// Wait for it as a writer of what the person made. One still busy then is
    /// left to the process exit: a copy whose file it cut is not kept, and one
    /// the index does not name yet is listed again from its file.
    pub(super) fn finish(&mut self, budget: &mut StopBudget) {
        self.worker.finish_by(budget.writer_deadline(Instant::now()));
    }
}
