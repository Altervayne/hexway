//! The shape the sound and media workers share: a named thread that enters
//! the multithreaded apartment, then runs its loop over one channel carrying
//! both the UI's commands and the OS callbacks' nudges, parked at zero CPU
//! until something arrives. Every object the loop makes lives and drops on
//! that thread, before it leaves the apartment. It stops on an explicit stop,
//! never on its channel closing (a callback still holds a sender), and only
//! once it served what arrived before the stop. Its owner waits for it
//! against a deadline: a worker stuck in a call to another process is
//! detached and named, never joined forever.

// -- Std Imports --
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::request_worker::STOP_DEADLINE;
use super::workers::WorkerSpawnError;
use crate::platform::ComApartment;

/// What arrives on a loop worker's channel.
pub(in crate::app) enum LoopInput<Input> {
    Work(Input),
    Stop,
}

/// Everything that waited, taken at once.
pub(in crate::app) struct Batch<Input> {
    pub(in crate::app) inputs: Vec<Input>,
    /// A stop arrived, or every sender is gone.
    pub(in crate::app) stop: bool,
    /// The wait ran out with nothing arriving.
    pub(in crate::app) timed_out: bool,
}

/// Wait for the next input, for `wait` at most when given, else until one
/// comes, then take everything else already waiting.
pub(in crate::app) fn next_batch<Input>(receiver: &Receiver<LoopInput<Input>>, wait: Option<Duration>) -> Batch<Input> {
    let mut batch = Batch {
        inputs: Vec::new(),
        stop: false,
        timed_out: false,
    };
    let first = match wait {
        Some(wait) => receiver.recv_timeout(wait),
        None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
    };
    let take = |input: LoopInput<Input>, batch: &mut Batch<Input>| match input {
        LoopInput::Work(input) => batch.inputs.push(input),
        LoopInput::Stop => batch.stop = true,
    };
    match first {
        Ok(input) => take(input, &mut batch),
        Err(RecvTimeoutError::Timeout) => batch.timed_out = true,
        Err(RecvTimeoutError::Disconnected) => batch.stop = true,
    }
    while let Ok(input) = receiver.try_recv() {
        take(input, &mut batch);
    }
    batch
}

/// Serve batches until a stop: the first with nothing waiting, then each as
/// it comes, waiting at most what `serve` returns. A batch that carries the
/// stop is still served when it brought inputs, so nothing sent before the
/// stop is lost.
pub(in crate::app) fn serve_batches<Input>(
    receiver: &Receiver<LoopInput<Input>>,
    mut serve: impl FnMut(Batch<Input>) -> Option<Duration>,
) {
    let mut batch = Batch {
        inputs: Vec::new(),
        stop: false,
        timed_out: false,
    };
    loop {
        let stop = batch.stop;
        if stop && batch.inputs.is_empty() {
            return;
        }
        let wait = serve(batch);
        if stop {
            return;
        }
        batch = next_batch(receiver, wait);
    }
}

/// A running loop worker. Dropping it stops it and waits up to the stop
/// deadline.
pub(in crate::app) struct LoopWorker<Input: Send + 'static> {
    name: String,
    inputs: Sender<LoopInput<Input>>,
    /// Receives one message as the thread's last act.
    done: Receiver<()>,
    thread: Option<JoinHandle<()>>,
}

impl<Input: Send + 'static> LoopWorker<Input> {
    /// Start a worker named `name` running `body` over its channel, in the
    /// multithreaded apartment; `body` also gets a sender, for the callbacks
    /// it registers.
    pub(in crate::app) fn spawn(
        name: &str,
        body: impl FnOnce(Receiver<LoopInput<Input>>, Sender<LoopInput<Input>>) + Send + 'static,
    ) -> Result<LoopWorker<Input>, WorkerSpawnError> {
        let (inputs, receiver) = channel();
        let callbacks = inputs.clone();
        let (done_sender, done) = channel();
        let thread = thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let apartment = ComApartment::enter_multithreaded();
                body(receiver, callbacks);
                drop(apartment);
                let _ = done_sender.send(());
            })
            .map_err(|error| WorkerSpawnError::ThreadCreationFailed {
                worker_name: name.to_owned(),
                reason: error.to_string(),
            })?;
        Ok(LoopWorker {
            name: name.to_owned(),
            inputs,
            done,
            thread: Some(thread),
        })
    }

    /// Hand the worker an input. Returns false when it has stopped.
    pub(in crate::app) fn send(&self, input: Input) -> bool {
        self.inputs.send(LoopInput::Work(input)).is_ok()
    }

    /// A sender to the worker, for what must reach it without the worker at
    /// hand.
    pub(in crate::app) fn sender(&self) -> Sender<LoopInput<Input>> {
        self.inputs.clone()
    }

    /// Ask the worker to stop at its next chance, without waiting.
    pub(in crate::app) fn signal_stop(&self) {
        let _ = self.inputs.send(LoopInput::Stop);
    }

    /// Let the worker go without waiting for it: it stops at its next chance
    /// on its own, so the caller's thread never waits on a call the worker
    /// is stuck in. What it would still write must be fenced off by the
    /// caller.
    pub(in crate::app) fn release(mut self) {
        self.signal_stop();
        self.thread = None;
    }

    /// Wait for the worker until `deadline`, then join it, or detach it and
    /// say so when it is still busy. Returns whether this call joined it.
    pub(in crate::app) fn finish_by(&mut self, deadline: Instant) -> bool {
        let Some(thread) = self.thread.take() else {
            return false;
        };
        let remaining = deadline.saturating_duration_since(Instant::now());
        match self.done.recv_timeout(remaining) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                let _ = thread.join();
                true
            }
            Err(RecvTimeoutError::Timeout) => {
                eprintln!(
                    "hexway: the {} worker did not stop in time; leaving it to the process exit",
                    self.name
                );
                false
            }
        }
    }
}

impl<Input: Send + 'static> Drop for LoopWorker<Input> {
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + STOP_DEADLINE);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LoopInput, LoopWorker, next_batch, serve_batches};
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    #[test]
    fn a_batch_takes_everything_waiting_and_notes_a_stop() {
        let (sender, receiver) = channel();
        for input in [1, 2, 3] {
            sender.send(LoopInput::Work(input)).unwrap();
        }
        sender.send(LoopInput::Stop).unwrap();
        let batch = next_batch(&receiver, None);
        assert_eq!(batch.inputs, [1, 2, 3]);
        assert!(batch.stop && !batch.timed_out);
        let empty = next_batch(&receiver, Some(Duration::from_millis(10)));
        assert!(empty.timed_out && empty.inputs.is_empty() && !empty.stop);
        drop(sender);
        assert!(next_batch::<u8>(&receiver, None).stop, "no sender left is a stop");
    }

    #[test]
    fn inputs_sent_before_a_stop_are_served_before_the_loop_ends() {
        let (sender, receiver) = channel();
        sender.send(LoopInput::Work(7)).unwrap();
        sender.send(LoopInput::Stop).unwrap();
        let mut served = Vec::new();
        serve_batches(&receiver, |batch| {
            served.push(batch.inputs);
            None
        });
        assert_eq!(served, [Vec::new(), vec![7]], "the first pass, then the batch the stop came with");
        let (sender, receiver) = channel::<LoopInput<u8>>();
        sender.send(LoopInput::Stop).unwrap();
        let mut passes = 0;
        serve_batches(&receiver, |_| {
            passes += 1;
            None
        });
        assert_eq!(passes, 1, "a stop alone is not served");
    }

    #[test]
    fn an_idle_worker_stops_at_once_even_while_a_callback_holds_a_sender() {
        let (held_sender, held_receiver) = channel();
        let worker = LoopWorker::<u8>::spawn("test-loop-idle", move |receiver, callbacks| {
            let _ = held_sender.send(callbacks);
            while !next_batch(&receiver, None).stop {}
        })
        .expect("the worker starts");
        let held = held_receiver.recv().expect("the callbacks' sender");
        let started = Instant::now();
        drop(worker);
        assert!(started.elapsed() < Duration::from_secs(1));
        drop(held);
    }

    #[test]
    fn a_worker_stuck_in_a_call_is_detached_at_the_deadline() {
        let mut worker = LoopWorker::<u8>::spawn("test-loop-stuck", |_receiver, _callbacks| {
            std::thread::sleep(Duration::from_secs(30));
        })
        .expect("the worker starts");
        let started = Instant::now();
        worker.signal_stop();
        worker.finish_by(Instant::now() + Duration::from_millis(100));
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(worker.send(1), "detached, its channel still takes input");
    }

    #[test]
    fn a_worker_let_go_never_holds_the_caller() {
        let (sender, stopped) = std::sync::mpsc::channel();
        let worker = LoopWorker::<u8>::spawn("test-loop-release", move |receiver, _callbacks| {
            std::thread::sleep(Duration::from_millis(300));
            let batch = next_batch(&receiver, None);
            let _ = sender.send(batch.stop);
        })
        .expect("the worker starts");
        let started = Instant::now();
        worker.release();
        assert!(started.elapsed() < Duration::from_millis(200), "the caller did not wait out the call");
        assert_eq!(stopped.recv_timeout(Duration::from_secs(5)), Ok(true), "the worker stops on its own");
    }
}
