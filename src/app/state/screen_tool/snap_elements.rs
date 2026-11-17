//! The controls inside apps for Hexsnap's smart selection, read through UI
//! Automation when "Find controls inside apps" is on, and never otherwise.
//! Once the pointer rests over a window in Region (a deadline on the
//! session's cue timer), the `uia` worker is asked about that window under
//! that point; the worker, in the multithreaded apartment, keeps one client
//! for all its questions, serves the newest first and passes over any a
//! newer one made stale. An answer names its session and its question: one
//! for a session that ended is dropped, and an older answer still serves
//! while a newer question is out, since the tool takes only what holds the
//! pointer. A slow, hung or elevated app costs the worker its timeouts and
//! leaves the frozen tiers as they were: the overlay never waits for it. A
//! worker that cannot start is tried once a session. The worker stops within
//! the request workers' deadline when Hexway quits.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::ActiveTool;
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::platform::{ElementsError, FoundElement, SystemEvent, element_reader};
use crate::screen_tools::{FoundArea, FoundElements, VirtualPoint, VirtualRect, control_role};

/// The most characters of an element's name the plate shows.
const LONGEST_NAME: usize = 80;

/// The window and the point a question is about.
pub(super) type ElementQuery = (isize, VirtualPoint);

/// One question for the worker: which session asks, its number among that
/// session's questions, and what it is about.
pub(super) struct ElementsRequest {
    session: u64,
    question: u64,
    query: ElementQuery,
}

/// The worker's answer: `None` when the question was passed over as stale,
/// or nothing could be read.
pub(super) struct ElementsAnswer {
    session: u64,
    question: u64,
    query: ElementQuery,
    found: Option<Vec<FoundElement>>,
}

/// The `uia` worker and what it answered.
pub(super) struct ElementsWorker {
    worker: RequestWorker<ElementsRequest>,
    outcomes: OutcomeQueue<ElementsAnswer>,
    /// The newest question asked, so the worker passes over the older ones.
    newest: Arc<AtomicU64>,
}

impl ElementsWorker {
    /// Start the worker; `make_reader` makes its reader on the worker, inside
    /// its apartment, and each answer calls `notify`.
    pub(super) fn spawn<Reader>(
        notify: impl Fn() + Send + 'static,
        make_reader: impl FnOnce() -> Reader + Send + 'static,
    ) -> Result<ElementsWorker, WorkerSpawnError>
    where
        Reader: FnMut(isize, (i32, i32), &AtomicBool) -> Result<Vec<FoundElement>, ElementsError> + 'static,
    {
        let outcomes = outcome_queue();
        let newest = Arc::new(AtomicU64::new(0));
        let latest = Arc::clone(&newest);
        let worker = RequestWorker::spawn_multithreaded_with("uia", ServeOrder::NewestFirst, Arc::clone(&outcomes), notify, move || {
            let mut read = make_reader();
            move |request: ElementsRequest, stop: &AtomicBool| {
                let ElementsRequest { session, question, query } = request;
                let stale = question < latest.load(Ordering::SeqCst);
                let found = (!stale).then(|| read(query.0, (query.1.x, query.1.y), stop)).and_then(|answer| {
                    answer.map_err(|error| eprintln!("hexway: no controls were found in the window under the pointer: {error}")).ok()
                });
                ElementsAnswer { session, question, query, found }
            }
        })?;
        Ok(ElementsWorker { worker, outcomes, newest })
    }
}

/// Hexsnap's questions to UI Automation: the worker once started, the
/// session they belong to, the newest asked and the newest answer taken.
#[derive(Default)]
pub(super) struct SnapElements {
    worker: Option<ElementsWorker>,
    session: u64,
    question: u64,
    taken: u64,
    asked: Option<ElementQuery>,
    /// The worker could not start this session.
    refused: bool,
}

impl SnapElements {
    /// Ask about `query` when `on`, starting the worker by `spawn` at the
    /// first question. Off, asked already, or with a worker that could not
    /// start this session, nothing is read. Returns whether it was asked.
    pub(super) fn ask(
        &mut self,
        on: bool,
        query: Option<ElementQuery>,
        spawn: impl FnOnce() -> Result<ElementsWorker, WorkerSpawnError>,
    ) -> bool {
        let Some(query) = query.filter(|query| on && !self.refused && self.asked != Some(*query)) else {
            return false;
        };
        if self.worker.is_none() {
            match spawn() {
                Ok(worker) => self.worker = Some(worker),
                Err(error) => {
                    eprintln!("hexway: {error}; controls inside apps are not found this time");
                    self.refused = true;
                    return false;
                }
            }
        }
        self.question += 1;
        let Some(worker) = self.worker.as_ref() else {
            return false;
        };
        worker.newest.store(self.question, Ordering::SeqCst);
        let request = ElementsRequest { session: self.session, question: self.question, query };
        if !worker.worker.request(request) {
            eprintln!("hexway: the uia worker stopped, so controls inside apps are not found");
            self.worker = None;
            return false;
        }
        self.asked = Some(query);
        true
    }

    /// The session ended: every answer to its questions is dropped, and a
    /// worker that could not start is tried again in the next.
    pub(super) fn let_go(&mut self) {
        self.session += 1;
        (self.asked, self.refused) = (None, false);
    }

    /// The newest answer for this session not yet taken, with what it is
    /// about, even while a newer question is out; answers for an ended
    /// session, or older than one taken, are dropped.
    pub(super) fn newest_answer(&mut self) -> Option<(ElementQuery, Vec<FoundElement>)> {
        let answers = self.worker.as_ref().map(|worker| take_outcomes(&worker.outcomes)).unwrap_or_default();
        let (session, taken) = (self.session, self.taken);
        let current = answers.into_iter().filter(|answer| answer.session == session && answer.question > taken);
        let newest = current.filter(|answer| answer.found.is_some()).max_by_key(|answer| answer.question)?;
        self.taken = newest.question;
        Some((newest.query, newest.found?))
    }

    /// Ask the worker to stop, without waiting; a read under way stops
    /// between its steps.
    pub(super) fn signal_stop(&self) {
        if let Some(worker) = &self.worker {
            worker.worker.signal_stop();
        }
    }

    /// Wait for the worker until `deadline`; a read held by an app that does
    /// not answer is left to the process exit.
    pub(super) fn finish_by(&mut self, deadline: Instant) {
        if let Some(worker) = &mut self.worker {
            worker.worker.finish_by(deadline);
        }
    }
}

/// `text` on one line: each run of spaces, line breaks, tabs and other
/// control characters becomes one space, none at either end.
fn one_line(text: &str) -> String {
    let words = text.split(|character: char| character.is_whitespace() || character.is_control());
    words.filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

/// What UI Automation found, as the tool reads it: rectangles on the
/// desktop, Hexway's role for each, and its words on one line, each name
/// cut to what the plate shows.
pub(super) fn found_elements(window: isize, found: Vec<FoundElement>) -> FoundElements {
    let elements = found.into_iter().map(|element| {
        let bounds = element.bounds;
        let area = VirtualRect { left: bounds.left, top: bounds.top, right: bounds.right, bottom: bounds.bottom };
        let whole = one_line(&element.name);
        let mut name: String = whole.chars().take(LONGEST_NAME).collect();
        if name.len() < whole.len() {
            name.push_str("...");
        }
        let (role, windows_role) = (control_role(element.control_type), one_line(&element.role));
        FoundArea { area, name, role, windows_role }
    });
    FoundElements { window, elements: elements.collect() }
}

impl AppState {
    /// The pointer moved over an overlay: once it rests, UI Automation is
    /// asked about what is under it, when Hexsnap finds controls inside apps.
    pub(super) fn rest_snap_pointer(&mut self) {
        let on = self.screen_tool.snap.find_controls;
        let session = self.screen_tool.session.as_mut().filter(|session| on && matches!(session.tool, ActiveTool::Snap(_)));
        if session.is_some_and(|session| session.cues.rest_from(Instant::now())) {
            self.arm_overlay_cues();
        }
    }

    /// The pointer rested: ask UI Automation about the window lit under it,
    /// when Region aims at one.
    pub(super) fn ask_snap_elements(&mut self) {
        let Some(session) = self.screen_tool.session.as_ref() else {
            return;
        };
        let ActiveTool::Snap(tool) = &session.tool else {
            return;
        };
        let query = tool.element_query(&session.windows);
        let poster = self.host.handle().worker_poster();
        let spawn = || {
            let notify = move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: the controls found could not be reported: {error}");
                }
            };
            ElementsWorker::spawn(notify, element_reader)
        };
        let on = self.screen_tool.snap.find_controls;
        self.screen_tool.snap_elements.ask(on, query, spawn);
    }

    /// UI Automation answered: the newest answer for the open session goes
    /// to the tool, which takes what holds the pointer.
    pub(super) fn drain_snap_elements(&mut self) {
        let Some(((window, _), found)) = self.screen_tool.snap_elements.newest_answer() else {
            return;
        };
        let found = found_elements(window, found);
        if self.with_snap(|tool, desk, _| tool.take_found(found, desk)) == Some(true) {
            self.invalidate_overlays();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ElementsWorker, SnapElements, found_elements};
    use crate::app::workers::WorkerSpawnError;
    use crate::platform::{ElementsError, FoundElement, ScreenRectangle};
    use crate::screen_tools::{ControlRole, VirtualPoint};
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::{Receiver, channel};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    const WAIT: Duration = Duration::from_secs(5);

    fn element(left: i32, name: &str) -> FoundElement {
        let bounds = ScreenRectangle { left, top: 0, right: 100, bottom: 50 };
        FoundElement { bounds, name: name.to_owned(), control_type: 50000, role: "button".to_owned() }
    }

    fn at(x: i32) -> Option<(isize, VirtualPoint)> {
        Some((7, VirtualPoint { x, y: 20 }))
    }

    /// A worker whose reads answer one element at once, each answer
    /// signalled on the receiver.
    fn spawn_fake() -> (impl FnOnce() -> Result<ElementsWorker, WorkerSpawnError>, Receiver<()>) {
        let (signal, signals) = channel::<()>();
        let spawn = move || {
            let notify = move || {
                let _ = signal.send(());
            };
            ElementsWorker::spawn(notify, || |_: isize, _: (i32, i32), _: &AtomicBool| Ok(vec![element(10, "Get started")]))
        };
        (spawn, signals)
    }

    #[test]
    fn with_find_controls_off_nothing_is_read_and_no_worker_starts() {
        let mut elements = SnapElements::default();
        assert!(!elements.ask(false, at(20), || panic!("no worker starts while it is off")));
        assert!(elements.worker.is_none());
        assert!(!elements.ask(true, None, || panic!("no window is lit: nothing to ask")));
    }

    #[test]
    fn an_answer_for_the_session_now_is_taken_and_one_for_an_ended_session_is_dropped() {
        let mut elements = SnapElements::default();
        let (spawn, signals) = spawn_fake();
        assert!(elements.ask(true, at(20), spawn));
        signals.recv_timeout(WAIT).expect("the worker answers");
        assert_eq!(elements.newest_answer().map(|(_, found)| found), Some(vec![element(10, "Get started")]));
        assert!(!elements.ask(true, at(20), || panic!("running")), "asked already");
        assert!(elements.ask(true, at(30), || panic!("running")));
        elements.let_go();
        signals.recv_timeout(WAIT).expect("the worker answers");
        assert_eq!(elements.newest_answer(), None, "the session ended before its answer came");
        let started = Instant::now();
        drop(elements);
        assert!(started.elapsed() < Duration::from_secs(3), "the worker stops within its deadline");
    }

    #[test]
    fn an_older_answer_still_serves_while_a_newer_question_is_out() {
        let mut elements = SnapElements::default();
        let (spawn, signals) = spawn_fake();
        assert!(elements.ask(true, at(20), spawn));
        signals.recv_timeout(WAIT).expect("the worker answers");
        // Question 2 goes out before answer 1 is looked at.
        elements.question += 1;
        let answer = elements.newest_answer();
        assert_eq!(answer.map(|(query, _)| query), at(20), "kept: the tool takes what holds the pointer");
        assert_eq!(elements.newest_answer(), None, "taken once");
    }

    #[test]
    fn a_worker_that_cannot_start_is_tried_once_a_session() {
        let mut elements = SnapElements::default();
        let refused = || Err(WorkerSpawnError::ThreadCreationFailed { worker_name: "uia".to_owned(), reason: "none".to_owned() });
        assert!(!elements.ask(true, at(20), refused));
        assert!(!elements.ask(true, at(30), || panic!("not tried again this session")));
        elements.let_go();
        assert!(!elements.ask(true, at(30), refused), "tried again in the next session");
    }

    #[test]
    fn a_question_made_stale_while_the_worker_was_busy_is_passed_over() {
        let (signal, signals) = channel::<()>();
        let (release, released) = channel::<()>();
        let (started, worker_started) = channel::<()>();
        let read_windows = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&read_windows);
        let spawn = move || {
            let notify = move || {
                let _ = signal.send(());
            };
            ElementsWorker::spawn(notify, move || {
                move |window: isize, _: (i32, i32), _: &AtomicBool| -> Result<Vec<FoundElement>, ElementsError> {
                    seen.lock().expect("the list").push(window);
                    if window == 1 {
                        let _ = started.send(());
                        let _ = released.recv();
                    }
                    Ok(Vec::new())
                }
            })
        };
        let mut elements = SnapElements::default();
        let point = VirtualPoint { x: 1, y: 1 };
        assert!(elements.ask(true, Some((1, point)), spawn));
        worker_started.recv_timeout(WAIT).expect("question 1 is read");
        for window in 2..=5 {
            assert!(elements.ask(true, Some((window, point)), || panic!("running")));
        }
        release.send(()).expect("question 1 waits for its release");
        for _ in 1..=5 {
            signals.recv_timeout(WAIT).expect("each question is answered");
        }
        assert_eq!(*read_windows.lock().expect("the list"), [1, 5], "2 to 4 were stale when the worker came to them");
    }

    #[test]
    fn found_elements_take_hexway_s_role_and_their_words_on_one_line_cut_for_the_plate() {
        let long = "x".repeat(100);
        let mut tabbed = element(10, "  Get\tstarted\r\n\u{7}now ");
        tabbed.role = " custom\nthing ".to_owned();
        tabbed.control_type = 50025;
        let found = found_elements(9, vec![tabbed, element(20, &long)]);
        assert_eq!(found.window, 9);
        let first = &found.elements[0];
        assert_eq!((first.area.left, first.name.as_str()), (10, "Get started now"));
        assert_eq!((first.role, first.windows_role.as_str()), (None, "custom thing"), "an unmapped type keeps Windows' word");
        assert_eq!(found.elements[1].name, format!("{}...", "x".repeat(80)));
        assert_eq!(found.elements[1].role, Some(ControlRole::Button));
    }
}
