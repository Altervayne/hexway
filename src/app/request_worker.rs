//! The shape every request worker shares: a named thread that enters its COM
//! apartment, parks on its request channel at zero CPU, serves what arrives in
//! order, queues each outcome for the UI thread and signals it. The signal is a
//! pending event the re-entrancy guard can delay but never drop, and the queue
//! is drained on every signal, so no result is stranded behind a lost wakeup.
//! A worker stops on an explicit stop request, never on its channel closing,
//! and its owner waits for it against a deadline: a worker stuck in the shell
//! is detached and named, never joined forever.

// -- Std Imports --
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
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

/// A running request worker. Dropping it stops it and waits up to the stop
/// deadline.
pub struct RequestWorker<Request: Send + 'static> {
    name: String,
    commands: Sender<WorkerCommand<Request>>,
    /// Checked between requests, so a batch stops at the next one.
    stop_flag: Arc<AtomicBool>,
    /// Receives one message as the thread's last act.
    done: Receiver<()>,
    thread: Option<JoinHandle<()>>,
}

impl<Request: Send + 'static> RequestWorker<Request> {
    /// Start a worker named `name` that answers each request with `serve`,
    /// pushes the outcome to `outcomes`, and calls `notify` after each batch.
    pub fn spawn<Outcome: Send + 'static>(
        name: &str,
        outcomes: OutcomeQueue<Outcome>,
        notify: impl Fn() + Send + 'static,
        mut serve: impl FnMut(Request) -> Outcome + Send + 'static,
    ) -> Result<RequestWorker<Request>, WorkerSpawnError> {
        let (commands, command_receiver) = channel::<WorkerCommand<Request>>();
        let (done_sender, done) = channel::<()>();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let thread_stop_flag = Arc::clone(&stop_flag);
        let thread = thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let _apartment = ComApartment::enter_single_threaded();
                serve_until_stopped(
                    &command_receiver,
                    &thread_stop_flag,
                    |request| {
                        let outcome = serve(request);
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

    /// Ask the worker to stop at its next chance, without waiting.
    pub fn signal_stop(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        let _ = self.commands.send(WorkerCommand::Stop);
    }

    /// Wait for the worker until `deadline`, then join it, or detach it and say
    /// so when it is still busy.
    pub fn finish_by(&mut self, deadline: Instant) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        let remaining = deadline.saturating_duration_since(Instant::now());
        match self.done.recv_timeout(remaining) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                let _ = thread.join();
            }
            Err(RecvTimeoutError::Timeout) => {
                eprintln!(
                    "hexway: the {} worker did not stop in time; leaving it to the process exit",
                    self.name
                );
            }
        }
    }
}

impl<Request: Send + 'static> Drop for RequestWorker<Request> {
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + STOP_DEADLINE);
    }
}

/// The worker loop: wait for a command, take every one already waiting, serve
/// the requests in order, then notify once. A stop request or the stop flag ends
/// it between requests.
fn serve_until_stopped<Request>(
    commands: &Receiver<WorkerCommand<Request>>,
    stop_flag: &AtomicBool,
    mut serve: impl FnMut(Request),
    notify: &impl Fn(),
) {
    let mut batch = VecDeque::new();
    while let Ok(first) = commands.recv() {
        batch.push_back(first);
        while let Ok(next) = commands.try_recv() {
            batch.push_back(next);
        }
        let mut served = false;
        while let Some(command) = batch.pop_front() {
            if stop_flag.load(Ordering::SeqCst) {
                return;
            }
            match command {
                WorkerCommand::Serve(request) => {
                    serve(request);
                    served = true;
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
    use super::{RequestWorker, outcome_queue, take_outcomes};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    #[test]
    fn requests_are_served_in_order_and_signalled() {
        let outcomes = outcome_queue();
        let signals = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&signals);
        let worker = RequestWorker::spawn(
            "test-order",
            Arc::clone(&outcomes),
            move || {
                counted.fetch_add(1, Ordering::SeqCst);
            },
            |request: u32| request * 10,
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
    fn a_worker_stuck_in_a_request_is_detached_at_the_deadline() {
        let outcomes = outcome_queue::<()>();
        let mut worker = RequestWorker::spawn(
            "test-stuck",
            outcomes,
            || {},
            |_: ()| {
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
    fn an_idle_worker_stops_promptly_even_while_a_sender_clone_lives() {
        let outcomes = outcome_queue::<u32>();
        let worker = RequestWorker::spawn("test-idle", outcomes, || {}, |request: u32| request)
            .expect("the worker starts");
        let clone = worker.commands.clone();
        let started = Instant::now();
        drop(worker);
        assert!(started.elapsed() < Duration::from_secs(1));
        drop(clone);
    }
}
