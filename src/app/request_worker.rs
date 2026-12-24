//! The shape every request worker shares: a named thread that enters its COM
//! apartment, parks on its request channel at zero CPU, serves what arrives in
//! order (signalling once per run, or after each answer a button waits on) or
//! the newest first (signalling each, for a view that wants what it shows now
//! soonest), queues each outcome for the UI thread and signals it. The signal is a
//! pending event the re-entrancy guard can delay but never drop, and the queue
//! is drained on every signal, so no result is stranded behind a lost wakeup.
//! A worker stops on an explicit stop request, never on its channel closing,
//! and its owner waits for it against a deadline: a worker stuck in the shell
//! is detached and named, never joined forever.

// -- Std Imports --
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::workers::WorkerSpawnError;
use crate::platform::ComApartment;

/// How long the owner waits for request workers to stop before detaching them.
pub const STOP_DEADLINE: Duration = Duration::from_secs(2);

// #################
// # Outcome queue #
// #################

/// Outcomes a worker reported and the UI thread has not taken yet.
pub type OutcomeQueue<Outcome> = Arc<Mutex<Vec<Outcome>>>;

/// A new, empty queue.
pub fn outcome_queue<Outcome>() -> OutcomeQueue<Outcome> {
    Arc::new(Mutex::new(Vec::new()))
}

/// Take every queued outcome, oldest first.
pub fn take_outcomes<Outcome>(queue: &OutcomeQueue<Outcome>) -> Vec<Outcome> {
    std::mem::take(&mut *queue.lock().unwrap_or_else(PoisonError::into_inner))
}

// ##################
// # Request worker #
// ##################

enum WorkerCommand<Request> {
    Serve(Request),
    Stop,
}

/// Which waiting request a worker serves next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServeOrder {
    /// The oldest, with one signal after each run of requests.
    InOrder,
    /// The oldest, with a signal after each one, so an answer never waits for
    /// the rest of its run.
    InOrderPromptly,
    /// The newest, with a signal after each one, so one slow request never
    /// holds back the rest.
    NewestFirst,
}

/// A running request worker. Dropping it stops it and waits up to the stop
/// deadline.
pub struct RequestWorker<Request: Send + 'static> {
    name: String,
    order: ServeOrder,
    commands: Sender<WorkerCommand<Request>>,
    /// Checked between requests, so a batch stops at the next one.
    stop_flag: Arc<AtomicBool>,
    /// Receives one message as the thread's last act.
    done: Receiver<()>,
    thread: Option<JoinHandle<()>>,
}

impl<Request: Send + 'static> RequestWorker<Request> {
    /// Start a worker named `name` that answers each request with `serve` in
    /// `order`, pushes the outcome to `outcomes`, and calls `notify`.
    /// `serve` is handed the stop flag, so a long request can stop between
    /// its own steps.
    pub fn spawn<Outcome: Send + 'static>(
        name: &str,
        order: ServeOrder,
        outcomes: OutcomeQueue<Outcome>,
        notify: impl Fn() + Send + 'static,
        serve: impl FnMut(Request, &AtomicBool) -> Outcome + Send + 'static,
    ) -> Result<RequestWorker<Request>, WorkerSpawnError> {
        Self::spawn_in(ComApartment::enter_single_threaded, name, order, outcomes, notify, move || serve)
    }

    /// As `spawn`, with the worker in the multithreaded apartment: for work
    /// whose COM objects want it, such as the image and recognition calls of
    /// the snap output worker.
    pub fn spawn_multithreaded<Outcome: Send + 'static>(
        name: &str,
        order: ServeOrder,
        outcomes: OutcomeQueue<Outcome>,
        notify: impl Fn() + Send + 'static,
        serve: impl FnMut(Request, &AtomicBool) -> Outcome + Send + 'static,
    ) -> Result<RequestWorker<Request>, WorkerSpawnError> {
        Self::spawn_in(ComApartment::enter_multithreaded, name, order, outcomes, notify, move || serve)
    }

    /// As `spawn_multithreaded`, with `serve` made by `make_serve` on the
    /// worker, inside its apartment: what it holds, such as a COM client
    /// kept from one request to the next, need not be `Send`, and is
    /// released before the worker leaves the apartment.
    pub fn spawn_multithreaded_with<Outcome: Send + 'static, Serve: FnMut(Request, &AtomicBool) -> Outcome + 'static>(
        name: &str,
        order: ServeOrder,
        outcomes: OutcomeQueue<Outcome>,
        notify: impl Fn() + Send + 'static,
        make_serve: impl FnOnce() -> Serve + Send + 'static,
    ) -> Result<RequestWorker<Request>, WorkerSpawnError> {
        Self::spawn_in(ComApartment::enter_multithreaded, name, order, outcomes, notify, make_serve)
    }

    fn spawn_in<Outcome: Send + 'static, Serve: FnMut(Request, &AtomicBool) -> Outcome + 'static>(
        enter_apartment: fn() -> ComApartment,
        name: &str,
        order: ServeOrder,
        outcomes: OutcomeQueue<Outcome>,
        notify: impl Fn() + Send + 'static,
        make_serve: impl FnOnce() -> Serve + Send + 'static,
    ) -> Result<RequestWorker<Request>, WorkerSpawnError> {
        let (commands, command_receiver) = channel::<WorkerCommand<Request>>();
        let (done_sender, done) = channel::<()>();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let thread_stop_flag = Arc::clone(&stop_flag);
        let thread = thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let _apartment = enter_apartment();
                // Made after the apartment, so dropped before it.
                let mut serve = make_serve();
                serve_until_stopped(
                    &command_receiver,
                    &thread_stop_flag,
                    order,
                    |request| {
                        let outcome = serve(request, &thread_stop_flag);
                        outcomes
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push(outcome);
                    },
                    &notify,
                );
                let _ = done_sender.send(());
            })
            .map_err(|error| WorkerSpawnError::ThreadCreationFailed {
                worker_name: name.to_owned(),
                reason: error.to_string(),
            })?;
        Ok(RequestWorker {
            name: name.to_owned(),
            order,
            commands,
            stop_flag,
            done,
            thread: Some(thread),
        })
    }

    /// Hand the worker a request. Returns false when it has stopped.
    pub fn request(&self, request: Request) -> bool {
        self.commands.send(WorkerCommand::Serve(request)).is_ok()
    }

    /// What hands the worker a request as `request` does, from wherever it is
    /// held, such as an action at session end.
    pub fn requester(&self) -> impl Fn(Request) -> bool + Send + 'static + use<Request> {
        let commands = self.commands.clone();
        move |request| commands.send(WorkerCommand::Serve(request)).is_ok()
    }

    /// Ask the worker to stop at its next chance, without waiting.
    pub fn signal_stop(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        let _ = self.commands.send(WorkerCommand::Stop);
    }

    /// What asks the worker to stop as `signal_stop` does, from wherever it
    /// is held, such as an action at session end.
    pub fn stopper(&self) -> impl Fn() + Send + 'static + use<Request> {
        let (stop_flag, commands) = (Arc::clone(&self.stop_flag), self.commands.clone());
        move || {
            stop_flag.store(true, Ordering::SeqCst);
            let _ = commands.send(WorkerCommand::Stop);
        }
    }

    /// Ask a worker serving in order to stop once every request handed over
    /// before is served, without waiting. Not for one serving the newest
    /// first, which would take the stop before the rest.
    pub fn signal_stop_after_queue(&self) {
        debug_assert!(self.order != ServeOrder::NewestFirst, "the {} worker serves the newest first", self.name);
        let _ = self.commands.send(WorkerCommand::Stop);
    }

    /// Whether the worker's thread has come to its end, so dropping it waits
    /// for nothing.
    pub fn has_ended(&self) -> bool {
        !matches!(self.done.try_recv(), Err(TryRecvError::Empty))
    }

    /// Wait for the worker until `deadline`, then join it, or detach it and say
    /// so when it is still busy. Returns whether this call joined it.
    pub fn finish_by(&mut self, deadline: Instant) -> bool {
        finish_thread_by(&self.name, &mut self.thread, &self.done, deadline)
    }
}

/// Wait for the thread named `name` until `deadline`, as its last act sends
/// on `done`, then join it, or detach it and say so when it is still busy.
/// Returns whether this call joined it; a thread already taken is not.
pub(in crate::app) fn finish_thread_by(
    name: &str,
    thread: &mut Option<JoinHandle<()>>,
    done: &Receiver<()>,
    deadline: Instant,
) -> bool {
    let Some(thread) = thread.take() else {
        return false;
    };
    match done.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(()) | Err(RecvTimeoutError::Disconnected) => {
            let _ = thread.join();
            true
        }
        Err(RecvTimeoutError::Timeout) => {
            eprintln!("hexway: the {name} worker did not stop in time; leaving it to the process exit");
            false
        }
    }
}

impl<Request: Send + 'static> Drop for RequestWorker<Request> {
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + STOP_DEADLINE);
    }
}

/// The worker loop: wait for a command, take every one waiting (again after
/// each request), serve them in `order`, and notify. A stop request or the
/// stop flag ends it between requests.
fn serve_until_stopped<Request>(
    commands: &Receiver<WorkerCommand<Request>>,
    stop_flag: &AtomicBool,
    order: ServeOrder,
    mut serve: impl FnMut(Request),
    notify: &impl Fn(),
) {
    let mut batch = VecDeque::new();
    while let Ok(first) = commands.recv() {
        batch.push_back(first);
        let mut served = false;
        loop {
            while let Ok(next) = commands.try_recv() {
                batch.push_back(next);
            }
            let next = match order {
                ServeOrder::InOrder | ServeOrder::InOrderPromptly => batch.pop_front(),
                ServeOrder::NewestFirst => batch.pop_back(),
            };
            let Some(command) = next else {
                break;
            };
            if stop_flag.load(Ordering::SeqCst) {
                return;
            }
            match command {
                WorkerCommand::Serve(request) => {
                    serve(request);
                    match order {
                        ServeOrder::InOrder => served = true,
                        ServeOrder::InOrderPromptly | ServeOrder::NewestFirst => notify(),
                    }
                }
                WorkerCommand::Stop => return,
            }
        }
        if served {
            notify();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RequestWorker, ServeOrder, outcome_queue, take_outcomes};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    #[test]
    fn requests_are_served_in_order_and_signalled() {
        let outcomes = outcome_queue();
        let signals = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&signals);
        let worker = RequestWorker::spawn(
            "test-order",
            ServeOrder::InOrder,
            Arc::clone(&outcomes),
            move || {
                counted.fetch_add(1, Ordering::SeqCst);
            },
            |request: u32, _: &AtomicBool| request * 10,
        )
        .expect("the worker starts");
        for request in 1..=5 {
            assert!(worker.request(request));
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while outcomes.lock().unwrap().len() < 5 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(worker);
        assert_eq!(take_outcomes(&outcomes), [10, 20, 30, 40, 50]);
        assert!(signals.load(Ordering::SeqCst) >= 1);
        assert!(take_outcomes(&outcomes).is_empty());
    }

    #[test]
    fn a_newest_first_worker_serves_the_latest_request_next_and_signals_each() {
        let outcomes = outcome_queue();
        let (signal, signals) = channel::<()>();
        let (started, worker_started) = channel::<()>();
        let (release, released) = channel::<()>();
        let worker = RequestWorker::spawn(
            "test-newest",
            ServeOrder::NewestFirst,
            Arc::clone(&outcomes),
            move || {
                let _ = signal.send(());
            },
            move |request: u32, _: &AtomicBool| {
                // Request 1 holds the worker until the others are queued.
                if request == 1 {
                    let _ = started.send(());
                    let _ = released.recv();
                }
                request
            },
        )
        .expect("the worker starts");
        assert!(worker.request(1));
        let wait = Duration::from_secs(5);
        worker_started.recv_timeout(wait).expect("the worker takes request 1");
        for request in 2..=4 {
            assert!(worker.request(request));
        }
        release.send(()).expect("request 1 waits for its release");
        for _ in 0..4 {
            signals.recv_timeout(wait).expect("each request is signalled");
        }
        drop(worker);
        assert_eq!(take_outcomes(&outcomes), [1, 4, 3, 2]);
        assert!(signals.try_recv().is_err(), "one signal per request");
    }

    #[test]
    fn an_in_order_prompt_worker_signals_an_answer_before_the_next_request_ends() {
        let outcomes = outcome_queue();
        let (signal, signals) = channel::<()>();
        let (release, released) = channel::<()>();
        let worker = RequestWorker::spawn(
            "test-prompt",
            ServeOrder::InOrderPromptly,
            Arc::clone(&outcomes),
            move || {
                let _ = signal.send(());
            },
            move |request: u32, _: &AtomicBool| {
                // Request 2 holds the worker until request 1's signal was seen.
                if request == 2 {
                    let _ = released.recv();
                }
                request
            },
        )
        .expect("the worker starts");
        assert!(worker.request(1));
        assert!(worker.request(2));
        let wait = Duration::from_secs(5);
        signals.recv_timeout(wait).expect("request 1 is signalled on its own");
        assert_eq!(take_outcomes(&outcomes), [1]);
        release.send(()).expect("request 2 waits for its release");
        signals.recv_timeout(wait).expect("request 2 is signalled");
        drop(worker);
        assert_eq!(take_outcomes(&outcomes), [2]);
    }

    #[test]
    fn a_worker_stuck_in_a_request_is_detached_at_the_deadline() {
        let outcomes = outcome_queue::<()>();
        let mut worker = RequestWorker::spawn(
            "test-stuck",
            ServeOrder::InOrder,
            outcomes,
            || {},
            |_: (), _: &AtomicBool| {
                std::thread::sleep(Duration::from_secs(30));
            },
        )
        .expect("the worker starts");
        worker.request(());
        std::thread::sleep(Duration::from_millis(50));
        let started = Instant::now();
        worker.signal_stop();
        worker.finish_by(Instant::now() + Duration::from_millis(100));
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn a_multithreaded_worker_serves_in_order_and_signals() {
        let outcomes = outcome_queue();
        let (signal, signals) = channel::<()>();
        let worker = RequestWorker::spawn_multithreaded(
            "test-multithreaded",
            ServeOrder::InOrderPromptly,
            Arc::clone(&outcomes),
            move || {
                let _ = signal.send(());
            },
            |request: u32, _: &AtomicBool| request + 1,
        )
        .expect("the worker starts");
        assert!(worker.request(1) && worker.request(2));
        let wait = Duration::from_secs(5);
        for _ in 0..2 {
            signals.recv_timeout(wait).expect("each answer is signalled");
        }
        drop(worker);
        assert_eq!(take_outcomes(&outcomes), [2, 3]);
    }

    #[test]
    fn a_worker_whose_state_is_made_on_it_keeps_that_state_and_drops_it_on_its_own_thread() {
        let outcomes = outcome_queue();
        let (dropped, drops) = channel::<std::thread::ThreadId>();
        struct OnThread(std::rc::Rc<std::sync::mpsc::Sender<std::thread::ThreadId>>);
        impl Drop for OnThread {
            fn drop(&mut self) {
                let _ = self.0.send(std::thread::current().id());
            }
        }
        let worker = RequestWorker::spawn_multithreaded_with("test-made", ServeOrder::InOrder, Arc::clone(&outcomes), || {}, move || {
            // Not `Send`: made and kept on the worker.
            let state = OnThread(std::rc::Rc::new(dropped));
            let mut served = 0;
            move |request: u32, _: &AtomicBool| {
                let _ = &state;
                served += 1;
                request + served
            }
        })
        .expect("the worker starts");
        assert!(worker.request(10) && worker.request(10));
        let deadline = Instant::now() + Duration::from_secs(5);
        while outcomes.lock().unwrap().len() < 2 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(worker);
        assert_eq!(take_outcomes(&outcomes), [11, 12], "the state lasts from one request to the next");
        let thread = drops.recv_timeout(Duration::from_secs(1)).expect("the state is dropped when the worker stops");
        assert_ne!(thread, std::thread::current().id(), "on the worker, inside its apartment");
    }

    #[test]
    fn an_idle_worker_stops_promptly_even_while_a_sender_clone_lives() {
        let outcomes = outcome_queue::<u32>();
        let worker = RequestWorker::spawn(
            "test-idle",
            ServeOrder::InOrder,
            outcomes,
            || {},
            |request: u32, _: &AtomicBool| request,
        )
        .expect("the worker starts");
        let clone = worker.commands.clone();
        let started = Instant::now();
        drop(worker);
        assert!(started.elapsed() < Duration::from_secs(1));
        drop(clone);
    }

    #[test]
    fn a_stop_after_the_queue_serves_every_request_handed_over_first() {
        let (go, gate) = channel::<()>();
        let gate = std::sync::Mutex::new(gate);
        let outcomes = outcome_queue();
        let serve = move |request: u32, _: &AtomicBool| {
            if request == 1 {
                let _ = gate.lock().unwrap().recv_timeout(Duration::from_secs(5));
            }
            request
        };
        let mut worker = RequestWorker::spawn("test-after-queue", ServeOrder::InOrderPromptly, Arc::clone(&outcomes), || {}, serve)
            .expect("the worker starts");
        assert!(worker.request(1) && worker.request(2) && worker.request(3));
        worker.signal_stop_after_queue();
        go.send(()).expect("the first request waits");
        assert!(worker.finish_by(Instant::now() + Duration::from_secs(5)), "it ends after the queue");
        assert_eq!(take_outcomes(&outcomes), [1, 2, 3], "every request handed over is served");
    }
}
