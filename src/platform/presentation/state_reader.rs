//! The one thread that asks Windows for the notification state. Windows
//! passes the question to the first `Shell_TrayWnd` and waits up to 7 s for
//! its answer, so with Explorer frozen a question holds its thread that long
//! and then says busy. It waits here: a caller asks and goes on, hearing by
//! `PresentingRead` when presenting began or ended, or waits for a fresh
//! answer at most `ANSWER_BOUND`, no longer than its question lasts, and not
//! at all behind a question already late. The thread starts with the first ask and lasts as long as the
//! process, whose end stops it wherever it waits; it is never joined, since
//! Explorer may hold it.

// -- Std Imports --
use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::UI::Shell::{QUERY_USER_NOTIFICATION_STATE, SHQueryUserNotificationState};

// -- Crate Imports --
use super::state_asks::{ANSWER_BOUND, StateAsks};
use crate::platform::callback_guard::caught;
use crate::platform::system_event::SystemEvent;
use crate::platform::taskbar::CallEvent;
use crate::platform::tray::trace_start;
use crate::platform::worker_wakeup::WorkerPoster;

/// The thread's name.
const READER_THREAD: &str = "notification-state";
/// A question that took longer leaves a line of the shell trace.
const SLOW: Duration = Duration::from_millis(100);

/// The questions and the thread that puts them to Windows with `query`.
pub(super) struct StateReader {
    query: fn() -> Option<QUERY_USER_NOTIFICATION_STATE>,
    start: fn(&'static StateReader) -> io::Result<()>,
    desk: Mutex<Desk>,
    asked: Condvar,
}

/// What the callers and the thread share.
struct Desk {
    asks: StateAsks,
    /// The callers waiting for an answer.
    waiting: Vec<Arc<CallEvent>>,
    /// Who hears that presenting began or ended.
    poster: Option<WorkerPoster>,
    /// The thread runs.
    running: bool,
}

/// Ask Windows, however long it takes.
pub(super) fn query_windows() -> Option<QUERY_USER_NOTIFICATION_STATE> {
    // SAFETY: a query with no arguments.
    unsafe { SHQueryUserNotificationState() }.ok()
}

impl StateReader {
    /// The reader whose thread asks with `query`.
    pub(super) const fn new(query: fn() -> Option<QUERY_USER_NOTIFICATION_STATE>) -> StateReader {
        StateReader::starting_with(query, start_thread)
    }

    /// As `new`, its thread started by `start`.
    pub(super) const fn starting_with(
        query: fn() -> Option<QUERY_USER_NOTIFICATION_STATE>,
        start: fn(&'static StateReader) -> io::Result<()>,
    ) -> StateReader {
        let desk = Desk { asks: StateAsks::new(), waiting: Vec::new(), poster: None, running: false };
        StateReader { query, start, desk: Mutex::new(desk), asked: Condvar::new() }
    }

    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ask, and wait for nothing: `poster` hears it when presenting began or
    /// ended.
    pub(super) fn ask(&'static self, poster: WorkerPoster) {
        let mut desk = self.desk();
        desk.poster = Some(poster);
        self.put_question(&mut desk);
    }

    /// The last answer trusted, however old.
    pub(super) fn last(&self) -> Option<QUERY_USER_NOTIFICATION_STATE> {
        self.desk().asks.last()
    }

    /// The state now, waiting at most `ANSWER_BOUND` and answering what is
    /// sent to this thread meanwhile. `None` when no answer came in time, or
    /// none will: the question failed, or no thread runs to put it.
    pub(super) fn now(&'static self) -> Option<QUERY_USER_NOTIFICATION_STATE> {
        let began = Instant::now();
        let (event, question) = {
            let mut desk = self.desk();
            if let Some(state) = desk.asks.fresh(began) {
                return Some(state);
            }
            let question = self.put_question(&mut desk);
            if !desk.running || desk.asks.is_late(began) {
                return None;
            }
            let event = Arc::new(CallEvent::create()?);
            desk.waiting.push(Arc::clone(&event));
            (event, question)
        };
        loop {
            let now = Instant::now();
            let left = ANSWER_BOUND.saturating_sub(now.duration_since(began));
            let mut desk = self.desk();
            let fresh = desk.asks.fresh(now);
            let over = desk.asks.has_ended(question) || desk.asks.is_late(now);
            if fresh.is_some() || over || left.is_zero() {
                desk.waiting.retain(|waiting| !Arc::ptr_eq(waiting, &event));
                return fresh;
            }
            drop(desk);
            event.rest(left);
        }
    }

    /// Leave a question for the thread, started when it does not run; one
    /// that cannot start is tried again at the next ask. Returns the
    /// question's number.
    fn put_question(&'static self, desk: &mut Desk) -> u64 {
        let question = desk.asks.ask();
        if !desk.running {
            match (self.start)(self) {
                Ok(()) => desk.running = true,
                Err(error) => eprintln!("hexway: Windows cannot be asked whether the person presents: {error}"),
            }
        }
        self.asked.notify_one();
        question
    }

    /// Put each question in turn, for as long as the process lasts.
    fn run(&self) {
        let mut desk = self.desk();
        loop {
            let began = Instant::now();
            if !desk.asks.begin(began) {
                desk = self.asked.wait(desk).unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            drop(desk);
            let query = self.query;
            let answer = caught(query).flatten();
            let ended = Instant::now();
            trace_slow(ended.duration_since(began), answer);
            desk = self.desk();
            let news = desk.asks.end(ended, answer);
            desk.waiting.iter().for_each(|event| event.signal());
            // A host that is gone hears nothing; a full queue hears it at
            // the next minute's look.
            if let Some(poster) = desk.poster.filter(|_| news) {
                let _ = poster.post_signal(SystemEvent::PresentingRead);
            }
        }
    }
}

/// Start the thread of `reader`, and keep nothing to wait for it by.
fn start_thread(reader: &'static StateReader) -> io::Result<()> {
    thread::Builder::new().name(READER_THREAD.to_owned()).spawn(move || reader.run()).map(drop)
}

/// Trace a question that `took` long, and what it was answered.
fn trace_slow(took: Duration, answer: Option<QUERY_USER_NOTIFICATION_STATE>) {
    if took > SLOW {
        trace_start("notification state slow", || {
            let state = answer.map_or_else(|| "none".to_owned(), |state| state.0.to_string());
            format!("(took={} ms state={state})", took.as_millis())
        });
    }
}
