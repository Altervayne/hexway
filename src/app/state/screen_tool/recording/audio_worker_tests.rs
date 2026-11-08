//! The `record-audio` loop on stand-in captures: packets keep their stamps,
//! a capture that fails or whose device stops being the default is released
//! and opened again, for the microphone as for the system's sound, a device
//! Windows keeps from apps is asked once, and a raised stop ends the thread.

// -- Std Imports --
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

// -- Crate Imports --
use super::audio_worker::{SoundSource, SoundSystem, SoundWorker, capture_sound};
use crate::platform::{CapturedSound, RecordingStop, SoundDevice, SoundFailure};
use crate::screen_tools::SoundPacket;

/// One read's wait, in clock units; the stand-in counter runs 1 s ahead of
/// the recording's clock.
const READ: i64 = 100_000;
const COUNTER_AHEAD: i64 = 10_000_000;
const LOST: SoundFailure = SoundFailure { code: 0x8889_0004 };
/// `E_ACCESSDENIED`: Windows' privacy settings keep apps from the device.
const DENIED: SoundFailure = SoundFailure { code: 0x8007_0005 };

type Log = Rc<RefCell<Vec<String>>>;

/// A capture playing a script of reads and of answers to whether it is
/// still on the default device; it notes when it is released.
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

/// Run the loop on `device` for `sleeps` reads over `opens`; what it sent,
/// and whether a capture opened.
fn run_device(
    device: SoundDevice,
    sleeps: u32,
    opens: Vec<Result<FakeSource, SoundFailure>>,
    log: &Log,
) -> (Vec<SoundPacket>, bool) {
    let mut system = FakeSystem { clock: 0, sleeps, opens: opens.into(), log: Rc::clone(log) };
    let (sender, packets) = channel();
    let opened = AtomicBool::new(false);
    capture_sound(&mut system, device, (&sender, &opened));
    drop(system);
    (packets.try_iter().collect(), opened.load(Ordering::SeqCst))
}

fn run_opened(sleeps: u32, opens: Vec<Result<FakeSource, SoundFailure>>, log: &Log) -> (Vec<SoundPacket>, bool) {
    run_device(SoundDevice::SystemSound, sleeps, opens, log)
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
fn a_new_default_device_releases_the_capture_and_opens_it_on_the_new_one_for_either_source() {
    for device in [SoundDevice::SystemSound, SoundDevice::Microphone] {
        let log = Log::default();
        let built_in = source('A', &log, Vec::new(), &[false]);
        let headset = source('B', &log, Vec::new(), &[]);
        run_device(device, 60, vec![Ok(built_in), Ok(headset)], &log);
        assert_eq!(*log.borrow(), ["open A at 1", "release A", "open B at 51", "release B"], "{device:?}: looked at each half second");
    }
}

#[test]
fn an_unplugged_microphone_is_opened_again_once_one_is_back_and_its_packets_keep_their_stamps() {
    let log = Log::default();
    let unplugged = source('A', &log, vec![Ok(heard(0)), Err(LOST)], &[]);
    let back = source('B', &log, vec![Ok(heard(52 * READ))], &[]);
    let (sent, opened) = run_device(SoundDevice::Microphone, 60, vec![Ok(unplugged), Err(LOST), Ok(back)], &log);
    assert!(opened);
    assert_eq!(*log.borrow(), ["open A at 1", "release A", "refused at 3", "open B at 53", "release B"]);
    assert_eq!(sent.iter().map(|packet| packet.at).collect::<Vec<_>>(), [0, 52 * READ], "the gap is left to the stamps");
}

#[test]
fn a_device_windows_keeps_from_apps_is_asked_once_and_never_opens() {
    let log = Log::default();
    let never = source('A', &log, Vec::new(), &[]);
    let (sent, opened) = run_device(SoundDevice::Microphone, 200, vec![Err(DENIED), Ok(never)], &log);
    assert!(!opened && sent.is_empty());
    assert_eq!(log.borrow()[0], "refused at 1");
    assert!(!log.borrow().iter().any(|line| line.starts_with("open")), "{:?}", log.borrow());
}

#[test]
fn with_no_device_it_tries_again_each_half_second_and_a_packet_without_a_stamp_takes_its_arrival() {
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
    let worker = SoundWorker::spawn(SoundDevice::Microphone, (sender, Arc::clone(&opened)), |stop| Some(Idle(stop)))
        .expect("the thread starts");
    worker.raise();
    // The thread's sender goes as it ends; the long wait only guards a hang.
    assert_eq!(packets.recv_timeout(Duration::from_secs(60)), Err(RecvTimeoutError::Disconnected));
    assert!(!opened.load(Ordering::SeqCst), "nothing opened");
    drop(worker);
}
