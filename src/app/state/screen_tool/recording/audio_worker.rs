//! The thread a recording's sound is captured on, named `record-audio`, one
//! per source a recording takes: the system's sound, the microphone. It
//! enters the multithreaded apartment, and the capture is opened, read and
//! released on it before it leaves (`platform_sound`). Every few
//! milliseconds it reads what the capture holds, stamps each packet on the
//! recording's clock and sends it to the recording thread, which alone
//! writes the file. A capture that fails (its device unplugged) or whose
//! device is no longer the default (headphones plugged in) is released and
//! opened again on the default; the moments in between come out as silence
//! where the sound is laid. With no device at all it tries again every half
//! second; a device Windows keeps from apps is not asked again. A stop
//! raised on its event ends it within one read, unless Windows holds it
//! inside an open; its owner raises the stop first, finishes the file, and
//! only then waits for it, briefly, never forever.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

// -- Crate Imports --
use crate::platform::{CapturedSound, ComApartment, RecordingStop, SoundDevice, SoundFailure};
use crate::screen_tools::{SOUND_CHANNELS, SoundPacket, packet_start};

const WORKER_NAME: &str = "record-audio";
/// How often the capture is read.
const READ_EVERY: Duration = Duration::from_millis(10);
/// How often the default device is looked at, and a capture that would not
/// open tried again, in 100-nanosecond units.
const LOOK_EVERY: i64 = 5_000_000;
/// How long a dropped worker waits for its thread before letting it go.
const JOIN_LIMIT: Duration = Duration::from_millis(500);

/// What the capture loop runs on: the platform, or a stand-in in tests.
pub(super) trait SoundSystem {
    type Source: SoundSource;
    /// Open a capture of the default device.
    fn open(&mut self) -> Result<Self::Source, SoundFailure>;
    /// Sleep for `wait`, or until the stop; true once stopped.
    fn sleep(&mut self, wait: Duration) -> bool;
    /// The recording's clock now, in 100-nanosecond units.
    fn now(&self) -> i64;
    /// A packet's `heard` time, on the recording's clock.
    fn on_clock(&self, heard: i64) -> i64;
}

/// An open capture.
pub(super) trait SoundSource {
    /// Every packet waiting, appended to `into`.
    fn read(&mut self, into: &mut Vec<CapturedSound>) -> Result<(), SoundFailure>;
    /// Whether it still reads the default device.
    fn still_default(&mut self) -> bool;
}

/// Capture `device` until the stop, sending each packet on `packets` and
/// setting `opened` once a capture opens; ends early once nobody listens,
/// or once Windows keeps the device from apps.
pub(super) fn capture_sound<System: SoundSystem>(
    system: &mut System,
    device: SoundDevice,
    (packets, opened): (&Sender<SoundPacket>, &AtomicBool),
) {
    let mut source: Option<System::Source> = None;
    let (mut look_at, mut failing) = (0, false);
    let mut read = Vec::new();
    while !system.sleep(READ_EVERY) {
        let now = system.now();
        if now >= look_at {
            look_at = now + LOOK_EVERY;
            if source.as_mut().is_some_and(|open| !open.still_default()) {
                eprintln!("hexway: the {device:?} capture's default device changed; the recording follows it");
                source = None;
            }
            if source.is_none() {
                match system.open() {
                    Ok(open) => {
                        (source, failing) = (Some(open), false);
                        opened.store(true, Ordering::SeqCst);
                    }
                    Err(failure) if failure.denied() => {
                        eprintln!("hexway: Windows keeps apps from the {device:?} capture, so it is not recorded");
                        return;
                    }
                    Err(failure) if !std::mem::replace(&mut failing, true) => {
                        eprintln!("hexway: the {device:?} capture cannot open now ({failure}); silence until it can");
                    }
                    Err(_) => {}
                }
            }
        }
        let Some(open) = source.as_mut() else {
            continue;
        };
        let result = open.read(&mut read);
        // Stamped from the last back: each packet was heard before the one
        // after it began, the last before it arrived.
        let mut heard_by = system.now();
        let stamped: Vec<SoundPacket> = read
            .drain(..)
            .rev()
            .map(|captured| {
                let frames = captured.samples.len() / SOUND_CHANNELS;
                let at = packet_start(captured.heard.map(|heard| system.on_clock(heard)), heard_by, frames);
                heard_by = at;
                SoundPacket { at, samples: captured.samples }
            })
            .collect();
        for packet in stamped.into_iter().rev() {
            if packets.send(packet).is_err() {
                return;
            }
        }
        if let Err(failure) = result {
            eprintln!("hexway: the {device:?} capture was lost ({failure}); it opens again");
            source = None;
            look_at = now;
        }
    }
}

// ##########
// # Worker #
// ##########

/// A running sound capture. Dropping it stops the capture and waits a short
/// while for its thread.
pub(super) struct SoundWorker {
    stop: RecordingStop,
    /// Receives one message as the thread's last act, after its apartment.
    done: Receiver<()>,
    thread: Option<JoinHandle<()>>,
}

impl SoundWorker {
    /// Capture `device` on a new thread from the system `make_system` makes
    /// there, given the stop, each packet sent on `packets`, `opened` set
    /// once a capture opens. None when the thread cannot start.
    pub(super) fn spawn<System: SoundSystem>(
        device: SoundDevice,
        (packets, opened): (Sender<SoundPacket>, Arc<AtomicBool>),
        make_system: impl FnOnce(RecordingStop) -> Option<System> + Send + 'static,
    ) -> Option<SoundWorker> {
        let stop = RecordingStop::new()
            .inspect_err(|failure| eprintln!("hexway: the recording's sound has no stop: {failure}"))
            .ok()?;
        let (done_sender, done) = channel::<()>();
        let thread_stop = stop.clone();
        let spawned = thread::Builder::new().name(WORKER_NAME.to_owned()).spawn(move || {
            let apartment = ComApartment::enter_multithreaded();
            // The system and its capture drop here, before the apartment is
            // left.
            if let Some(mut system) = make_system(thread_stop) {
                capture_sound(&mut system, device, (&packets, &opened));
            }
            drop(apartment);
            let _ = done_sender.send(());
        });
        match spawned {
            Ok(thread) => Some(SoundWorker { stop, done, thread: Some(thread) }),
            Err(error) => {
                eprintln!("hexway: the {WORKER_NAME} worker did not start: {error}");
                None
            }
        }
    }

    /// Ask the capture to stop, without waiting.
    pub(super) fn raise(&self) {
        self.stop.raise();
    }
}

impl Drop for SoundWorker {
    fn drop(&mut self) {
        self.stop.raise();
        let Some(thread) = self.thread.take() else {
            return;
        };
        match self.done.recv_timeout(JOIN_LIMIT) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                let _ = thread.join();
            }
            Err(RecvTimeoutError::Timeout) => {
                eprintln!("hexway: the {WORKER_NAME} worker did not stop in time; leaving it to the process exit");
            }
        }
    }
}
