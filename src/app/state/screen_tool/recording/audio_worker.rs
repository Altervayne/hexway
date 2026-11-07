//! The thread a recording's sound is captured on, named `record-audio`, one
//! per recording that records the system's sound. It enters the
//! multithreaded apartment, and the capture is opened, read and released on
//! it before it leaves. Every few milliseconds it reads what the capture
//! holds, stamps each packet on the recording's clock and sends it to the
//! recording thread, which alone writes the file. A capture that fails (its
//! device unplugged) or whose output is no longer the default (headphones
//! plugged in) is released and opened again on the default output; the
//! moments in between come out as silence where the sound is laid. With no
//! output at all it tries again every half second. A stop raised on its
//! event ends it within one read, unless Windows holds it inside an open;
//! its owner raises the stop first, finishes the file, and only then waits
//! for it, briefly, never forever.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::platform::{
    CapturedSound, ClockWake, ComApartment, FrameClock, RecordingStop, SoundFailure, SystemSoundCapture,
};
use crate::screen_tools::{SOUND_CHANNELS, SoundPacket, clock_units, packet_start};

const WORKER_NAME: &str = "record-audio";
/// How often the capture is read.
const READ_EVERY: Duration = Duration::from_millis(10);
/// How often the default output is looked at, and a capture that would not
/// open tried again, in 100-nanosecond units.
const LOOK_EVERY: i64 = 5_000_000;
/// How long a dropped worker waits for its thread before letting it go.
const JOIN_LIMIT: Duration = Duration::from_millis(500);

/// What the capture loop runs on: the platform, or a stand-in in tests.
pub(super) trait SoundSystem {
    type Source: SoundSource;
    /// Open a capture of the default output.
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
    /// Whether it still reads the default output.
    fn still_default(&mut self) -> bool;
}

/// Capture until the stop, sending each packet on `packets` and setting
/// `opened` once a capture opens; ends early once nobody listens.
pub(super) fn capture_sound<System: SoundSystem>(system: &mut System, packets: &Sender<SoundPacket>, opened: &AtomicBool) {
    let mut source: Option<System::Source> = None;
    let (mut look_at, mut failing) = (0, false);
    let mut read = Vec::new();
    while !system.sleep(READ_EVERY) {
        let now = system.now();
        if now >= look_at {
            look_at = now + LOOK_EVERY;
            if source.as_mut().is_some_and(|open| !open.still_default()) {
                eprintln!("hexway: the default output changed; the recording's sound follows it");
                source = None;
            }
            if source.is_none() {
                match system.open() {
                    Ok(open) => {
                        (source, failing) = (Some(open), false);
                        opened.store(true, Ordering::SeqCst);
                    }
                    Err(failure) if !std::mem::replace(&mut failing, true) => {
                        eprintln!("hexway: the system's sound cannot be recorded now ({failure}); silence until it can");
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
            eprintln!("hexway: the recording's sound was lost ({failure}); it opens again");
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
    /// Capture on a new thread from the system `make_system` makes there,
    /// given the stop, each packet sent on `packets`, `opened` set once a
    /// capture opens. None when the thread cannot start.
    pub(super) fn spawn<System: SoundSystem>(
        packets: Sender<SoundPacket>,
        opened: Arc<AtomicBool>,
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
                capture_sound(&mut system, &packets, &opened);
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

// ###################
// # Platform system #
// ###################

/// The platform's capture, on the recording's clock. Made on the capture's
/// thread and never leaves it.
pub(super) struct PlatformSound {
    clock: FrameClock,
    stop: RecordingStop,
    /// The recording clock's start, and the same moment on the performance
    /// counter, in 100-nanosecond units.
    started: Instant,
    counter_start: i64,
}

impl PlatformSound {
    pub(super) fn new(stop: RecordingStop, started: Instant, counter_start: i64) -> Option<PlatformSound> {
        let clock = FrameClock::new()
            .inspect_err(|failure| eprintln!("hexway: the recording's sound has no clock: {failure}"))
            .ok()?;
        Some(PlatformSound { clock, stop, started, counter_start })
    }
}

impl SoundSystem for PlatformSound {
    type Source = SystemSoundCapture;

    fn open(&mut self) -> Result<SystemSoundCapture, SoundFailure> {
        SystemSoundCapture::open()
    }

    fn sleep(&mut self, wait: Duration) -> bool {
        match self.clock.wait_until(Instant::now() + wait, &self.stop) {
            Ok(ClockWake::Due) => false,
            Ok(ClockWake::Stopped) => true,
            Err(failure) => {
                eprintln!("hexway: the recording's sound stops: {failure}");
                true
            }
        }
    }

    fn now(&self) -> i64 {
        clock_units(self.started.elapsed())
    }

    fn on_clock(&self, heard: i64) -> i64 {
        heard - self.counter_start
    }
}

impl SoundSource for SystemSoundCapture {
    fn read(&mut self, into: &mut Vec<CapturedSound>) -> Result<(), SoundFailure> {
        SystemSoundCapture::read(self, into)
    }

    fn still_default(&mut self) -> bool {
        SystemSoundCapture::still_default(self)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SoundSource, SoundSystem, SoundWorker, capture_sound};
    use crate::platform::{CapturedSound, RecordingStop, SoundFailure};
    use crate::screen_tools::SoundPacket;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{RecvTimeoutError, channel};
    use std::time::Duration;

    /// One read's wait, in clock units; the stand-in counter runs 1 s ahead
    /// of the recording's clock.
    const READ: i64 = 100_000;
    const COUNTER_AHEAD: i64 = 10_000_000;
    const LOST: SoundFailure = SoundFailure { code: 0x8889_0004 };

    type Log = Rc<RefCell<Vec<String>>>;

    /// A capture playing a script of reads and of answers to whether it is
    /// still on the default output; it notes when it is released.
    struct FakeSource {
        name: char,
        reads: VecDeque<Result<Vec<CapturedSound>, SoundFailure>>,
        defaults: VecDeque<bool>,
        log: Log,
    }

    impl SoundSource for FakeSource {
        fn read(&mut self, into: &mut Vec<CapturedSound>) -> Result<(), SoundFailure> {
            into.extend(self.reads.pop_front().unwrap_or(Ok(Vec::new()))?);
            Ok(())
        }

        fn still_default(&mut self) -> bool {
            self.defaults.pop_front().unwrap_or(true)
        }
    }

    impl Drop for FakeSource {
        fn drop(&mut self) {
            self.log.borrow_mut().push(format!("release {}", self.name));
        }
    }

    /// A clock that moves one read per sleep, for so many sleeps, and opens
    /// from a script.
    struct FakeSystem {
        clock: i64,
        sleeps: u32,
        opens: VecDeque<Result<FakeSource, SoundFailure>>,
        log: Log,
    }

    impl SoundSystem for FakeSystem {
        type Source = FakeSource;

        fn open(&mut self) -> Result<FakeSource, SoundFailure> {
            let opened = self.opens.pop_front().unwrap_or(Err(LOST));
            let said = opened.as_ref().map_or("refused".to_owned(), |source| format!("open {}", source.name));
            self.log.borrow_mut().push(format!("{said} at {}", self.clock / READ));
            opened
        }

        fn sleep(&mut self, _wait: Duration) -> bool {
            self.clock += READ;
            self.sleeps = self.sleeps.saturating_sub(1);
            self.sleeps == 0
        }

        fn now(&self) -> i64 {
            self.clock
        }

        fn on_clock(&self, heard: i64) -> i64 {
            heard - COUNTER_AHEAD
        }
    }

    fn source(name: char, log: &Log, reads: Vec<Result<Vec<CapturedSound>, SoundFailure>>, defaults: &[bool]) -> FakeSource {
        FakeSource { name, reads: reads.into(), defaults: defaults.iter().copied().collect(), log: Rc::clone(log) }
    }

    /// 10 ms of sound heard at `clock` on the recording's clock.
    fn heard(clock: i64) -> Vec<CapturedSound> {
        vec![CapturedSound { heard: Some(clock + COUNTER_AHEAD), samples: vec![1; 960] }]
    }

    /// Run the loop for `sleeps` reads over `opens`; what it sent, and
    /// whether a capture opened.
    fn run_opened(sleeps: u32, opens: Vec<Result<FakeSource, SoundFailure>>, log: &Log) -> (Vec<SoundPacket>, bool) {
        let mut system = FakeSystem { clock: 0, sleeps, opens: opens.into(), log: Rc::clone(log) };
        let (sender, packets) = channel();
        let opened = AtomicBool::new(false);
        capture_sound(&mut system, &sender, &opened);
        drop(system);
        (packets.try_iter().collect(), opened.load(Ordering::SeqCst))
    }

    fn run(sleeps: u32, opens: Vec<Result<FakeSource, SoundFailure>>, log: &Log) -> Vec<SoundPacket> {
        run_opened(sleeps, opens, log).0
    }

    #[test]
    fn the_capture_is_said_to_have_opened_only_once_one_did() {
        let log = Log::default();
        assert!(!run_opened(60, vec![Err(LOST), Err(LOST)], &log).1, "never opened");
        let later = source('A', &log, Vec::new(), &[]);
        assert!(run_opened(60, vec![Err(LOST), Ok(later)], &log).1, "opened at the second try");
    }

    #[test]
    fn a_capture_that_fails_is_released_and_opened_again_and_its_packets_keep_their_stamps() {
        let log = Log::default();
        let first = source('A', &log, vec![Ok(heard(0)), Err(LOST)], &[]);
        let second = source('B', &log, vec![Ok(heard(2 * READ))], &[]);
        let sent = run(4, vec![Ok(first), Ok(second)], &log);
        assert_eq!(sent.iter().map(|packet| packet.at).collect::<Vec<_>>(), [0, 2 * READ], "stamped where heard");
        assert_eq!(*log.borrow(), ["open A at 1", "release A", "open B at 3", "release B"]);
    }

    #[test]
    fn a_new_default_output_releases_the_capture_and_opens_it_on_the_new_one() {
        let log = Log::default();
        let speakers = source('A', &log, Vec::new(), &[false]);
        let headphones = source('B', &log, Vec::new(), &[]);
        run(60, vec![Ok(speakers), Ok(headphones)], &log);
        assert_eq!(*log.borrow(), ["open A at 1", "release A", "open B at 51", "release B"], "looked at each half second");
    }

    #[test]
    fn with_no_output_it_tries_again_each_half_second_and_a_packet_without_a_stamp_takes_its_arrival() {
        let log = Log::default();
        let unstamped = vec![CapturedSound { heard: None, samples: vec![1; 960] }];
        let later = source('A', &log, vec![Ok(unstamped)], &[]);
        let sent = run(102, vec![Err(LOST), Err(LOST), Ok(later)], &log);
        assert_eq!(*log.borrow(), ["refused at 1", "refused at 51", "open A at 101", "release A"]);
        assert_eq!(sent.iter().map(|packet| packet.at).collect::<Vec<_>>(), [101 * READ - READ], "its arrival less 10 ms");
    }

    #[test]
    fn packets_read_together_without_stamps_follow_one_another_up_to_their_arrival() {
        let log = Log::default();
        let unstamped = || CapturedSound { heard: None, samples: vec![1; 960] };
        let together = source('A', &log, vec![Ok(vec![unstamped(), unstamped(), unstamped()])], &[]);
        let sent = run(2, vec![Ok(together)], &log);
        let starts: Vec<i64> = sent.iter().map(|packet| packet.at).collect();
        assert_eq!(starts, [READ - 3 * READ, READ - 2 * READ, READ - READ], "read at 10 ms, 30 ms of sound");
    }

    /// A system with nothing to open that sleeps for real until the stop.
    struct Idle(RecordingStop);

    impl SoundSystem for Idle {
        type Source = FakeSource;

        fn open(&mut self) -> Result<FakeSource, SoundFailure> {
            Err(LOST)
        }

        fn sleep(&mut self, wait: Duration) -> bool {
            std::thread::sleep(wait);
            self.0.is_raised()
        }

        fn now(&self) -> i64 {
            0
        }

        fn on_clock(&self, heard: i64) -> i64 {
            heard
        }
    }

    #[test]
    fn a_raised_stop_ends_the_thread_without_the_worker_being_dropped() {
        let (sender, packets) = channel();
        let opened = Arc::new(AtomicBool::new(false));
        let worker = SoundWorker::spawn(sender, Arc::clone(&opened), |stop| Some(Idle(stop))).expect("the thread starts");
        worker.raise();
        // The thread's sender goes as it ends; the long wait only guards a hang.
        assert_eq!(packets.recv_timeout(Duration::from_secs(60)), Err(RecvTimeoutError::Disconnected));
        assert!(!opened.load(Ordering::SeqCst), "nothing opened");
        drop(worker);
    }
}
