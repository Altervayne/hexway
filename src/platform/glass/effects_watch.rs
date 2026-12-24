//! Following whether glass may show, on a thread of its own: Windows'
//! "Transparency effects" and what the compositor says of its own effects are
//! asked through WinRT, which no caller waits for. The thread reads when it
//! starts, when Windows says one of them changed, and when it is asked to; a
//! change is kept and signalled to the host. Until the first answer, and
//! wherever none comes, a signal is unknown: it is asked for again a few
//! times, then only once something changed. Idle costs one parked thread.

// -- Std Imports --
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::ask_queue::{Ask, Asker, ask_queue};
use super::effects_source::WindowsEffects;
use crate::platform::bounded_join::{WATCH_STOP_LIMIT, join_by};
use crate::platform::com::ComApartment;
use crate::platform::system_event::SystemEvent;
use crate::platform::window::WindowHandle;

/// What was last read. `None` is what Windows has not said, or would not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectsReading {
    /// "Transparency effects", as Windows applies it.
    pub transparency: Option<bool>,
    pub supported: Option<bool>,
    pub fast: Option<bool>,
}

impl EffectsReading {
    pub fn is_whole(self) -> bool {
        self.transparency.is_some() && self.supported.is_some() && self.fast.is_some()
    }
}

/// The waits before what Windows would not say is asked for again.
const RETRY_WAITS: [Duration; 3] = [Duration::from_secs(1), Duration::from_secs(5), Duration::from_secs(30)];

/// The code Windows refused each signal with, when it did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectsRefused {
    pub transparency: Option<u32>,
    pub supported: Option<u32>,
    pub fast: Option<u32>,
}

/// One reading, and why it is not whole.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct EffectsReport {
    pub(super) reading: EffectsReading,
    pub(super) refused: EffectsRefused,
}

/// Where the thread reads from.
pub(super) trait EffectsSource {
    fn read(&mut self) -> EffectsReport;
}

fn locked(latest: &Mutex<EffectsReport>) -> MutexGuard<'_, EffectsReport> {
    latest.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Read `source` into `latest` now and at each ask `next` gives, telling
/// `tell` when it changed, until the stop. Asks that came while it read are
/// one. A reading with a signal missing is made again after each of `waits`,
/// counted anew once a reading changed or an ask says that something did; an
/// ask that finds nothing new moves none of them.
fn follow(
    source: &mut dyn EffectsSource,
    next: &mut dyn FnMut(Option<Duration>) -> Option<Ask>,
    waits: &[Duration],
    latest: &Mutex<EffectsReport>,
    tell: &mut dyn FnMut(),
) {
    let mut left = waits.iter();
    let mut due: Option<Instant> = None;
    loop {
        let report = source.read();
        let reading = report.reading;
        if std::mem::replace(&mut *locked(latest), report).reading != reading {
            tell();
            (left, due) = (waits.iter(), None);
        }
        let now = Instant::now();
        if reading.is_whole() {
            due = None;
        } else if due.is_none_or(|due| due <= now) {
            due = left.next().map(|wait| now + *wait);
        }
        let mut ask = next(due.map(|due| due.saturating_duration_since(now)));
        while let Some(asked) = ask {
            match asked {
                Ask::Read => {}
                Ask::ReadAnew => (left, due) = (waits.iter(), None),
                Ask::Stop => return,
            }
            ask = next(Some(Duration::ZERO));
        }
    }
}

/// A running watch of whether effects may show. Dropping it stops it.
pub struct EffectsWatch {
    asks: Asker,
    latest: Arc<Mutex<EffectsReport>>,
    thread: Option<JoinHandle<()>>,
}

impl EffectsWatch {
    /// Begin following. `host` hears `GlassSignalsChanged` after each change,
    /// the first answer among them.
    pub fn start(host: WindowHandle) -> io::Result<EffectsWatch> {
        let poster = host.worker_poster();
        // The handle crosses as integer bits, which only name the window.
        let window = host.hwnd().0 as isize;
        let (asks, asked) = ask_queue();
        let latest = Arc::new(Mutex::new(EffectsReport::default()));
        let (kept, changes) = (Arc::clone(&latest), asks.clone());
        let thread = thread::Builder::new().name("glass-signals".to_owned()).spawn(move || {
            let _apartment = ComApartment::enter_multithreaded();
            asked.listen();
            let mut source = WindowsEffects::new(window, changes);
            follow(&mut source, &mut |limit| asked.next(limit), &RETRY_WAITS, &kept, &mut || drop(poster.post_signal(SystemEvent::GlassSignalsChanged)));
        })?;
        Ok(EffectsWatch { asks, latest, thread: Some(thread) })
    }

    /// What was last read. Never waits for Windows.
    pub fn latest(&self) -> EffectsReading {
        locked(&self.latest).reading
    }

    /// Why Windows did not say what is missing from `latest`.
    #[cfg_attr(not(test), expect(dead_code, reason = "only a test shows the codes"))]
    pub fn refused(&self) -> EffectsRefused {
        locked(&self.latest).refused
    }

    /// Have everything read again, without waiting: something may have
    /// changed that Windows did not say here. `anew` when something did that
    /// a refused signal may have waited for.
    pub fn read_again(&self, anew: bool) {
        self.asks.ask(if anew { Ask::ReadAnew } else { Ask::Read });
    }

    /// Tell the thread to stop, without waiting.
    pub fn signal_stop(&self) {
        self.asks.ask(Ask::Stop);
    }

    /// Wait for the thread until `deadline`; one Windows still holds then is
    /// let go.
    pub fn finish_by(&mut self, deadline: Instant) {
        if self.thread.take().is_some_and(|thread| join_by(thread, deadline).is_err()) {
            eprintln!("hexway: the glass signals still wait on Windows; their thread ends once it answers");
        }
    }
}

impl Drop for EffectsWatch {
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + WATCH_STOP_LIMIT);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Ask, EffectsReading, EffectsReport, EffectsSource, EffectsWatch, follow};
    use crate::platform::{WindowHandle, create_host_window};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    const FINE: EffectsReading = EffectsReading { transparency: Some(true), supported: Some(true), fast: Some(true) };
    const OFF: EffectsReading = EffectsReading { transparency: Some(false), ..FINE };

    /// Answers its script, then its last reading for good.
    struct Script {
        readings: Vec<EffectsReading>,
        reads: usize,
    }

    impl EffectsSource for Script {
        fn read(&mut self) -> EffectsReport {
            let reading = self.readings[self.reads.min(self.readings.len() - 1)];
            self.reads += 1;
            EffectsReport { reading, ..EffectsReport::default() }
        }
    }

    /// Follow `readings` over `asks`, with `waits` a wait each: the reads
    /// made, the changes told, and what is kept at the end. An ask of `None`
    /// is a wait that runs out; one with no end is met by the stop.
    fn followed(readings: &[EffectsReading], waits: usize, asks: &[Option<Ask>]) -> (usize, usize, EffectsReading) {
        let (mut told, latest) = (0, Mutex::new(EffectsReport::default()));
        let mut source = Script { readings: readings.to_vec(), reads: 0 };
        let mut left = asks.iter();
        let mut next = |limit: Option<Duration>| match limit {
            Some(Duration::ZERO) => None,
            None => Some(left.find_map(|ask| *ask).unwrap_or(Ask::Stop)),
            Some(limit) => {
                let ask = left.next().copied().unwrap_or(Some(Ask::Stop));
                if ask.is_none() {
                    std::thread::sleep(limit);
                }
                ask
            }
        };
        follow(&mut source, &mut next, &vec![Duration::from_millis(20); waits], &latest, &mut || told += 1);
        let kept = super::locked(&latest).reading;
        (source.reads, told, kept)
    }

    #[test]
    fn the_first_answer_is_told_and_then_only_a_change() {
        assert_eq!(followed(&[FINE, FINE, OFF], 3, &[Some(Ask::Read), Some(Ask::Read)]), (3, 2, OFF));
        assert_eq!(followed(&[FINE], 3, &[]), (1, 1, FINE));
    }

    #[test]
    fn a_source_that_answers_nothing_leaves_every_signal_unknown() {
        let nothing = EffectsReading::default();
        assert_eq!(followed(&[nothing], 0, &[Some(Ask::Read)]), (2, 0, nothing));
        assert_eq!(followed(&[FINE, nothing], 0, &[Some(Ask::Read)]), (2, 2, nothing), "an answer lost is lost");
    }

    #[test]
    fn asks_that_came_together_are_one_reading_and_a_stop_among_them_ends_it() {
        let mut asks = [Ask::Read, Ask::ReadAnew, Ask::Read, Ask::Stop, Ask::Read].into_iter();
        let latest = Mutex::new(EffectsReport::default());
        let mut source = Script { readings: vec![FINE], reads: 0 };
        follow(&mut source, &mut |_| asks.next(), &[], &latest, &mut || {});
        assert_eq!(source.reads, 1);
    }

    #[test]
    fn a_signal_windows_would_not_say_is_asked_for_a_few_times_more_then_left_alone() {
        let missing = EffectsReading { fast: None, ..FINE };
        assert_eq!(followed(&[missing], 3, &[None; 9]), (4, 1, missing), "once, then three times more");
        assert_eq!(followed(&[missing, missing, FINE], 3, &[None; 9]), (3, 2, FINE), "no more once it is said");
    }

    #[test]
    fn asks_that_find_nothing_new_give_no_try_back_and_a_change_gives_them_all() {
        let missing = EffectsReading { fast: None, ..FINE };
        let spent = [None, None, None];
        let stream = [Some(Ask::Read); 20];
        let asks = [&spent[..], &stream, &spent].concat();
        assert_eq!(followed(&[missing], 3, &asks).0, 1 + 3 + 20, "each ask reads once, and no wait follows");
        let asks = [&spent[..], &[Some(Ask::ReadAnew)], &spent, &spent].concat();
        assert_eq!(followed(&[missing], 3, &asks).0, 1 + 3 + 1 + 3);
    }

    #[test]
    fn the_compositor_answers_the_watch_for_any_window_of_another_thread() {
        // Hosts, never shown: their thread is not the watch's.
        let windows = [create_host_window().expect("a window"), create_host_window().expect("another")];
        for window in &windows {
            let watch = EffectsWatch::start(window.handle()).expect("a thread");
            let end = Instant::now() + Duration::from_secs(20);
            while !watch.latest().is_whole() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(watch.latest().is_whole(), "{:?} {:x?}", watch.latest(), watch.refused());
        }
    }

    #[test]
    fn a_watch_started_after_another_ended_still_reads() {
        // Each ends COM on its thread, and may take WinRT's libraries with it.
        for round in 0..8 {
            let mut watch = EffectsWatch::start(WindowHandle::for_test(0)).expect("a thread");
            watch.signal_stop();
            watch.finish_by(Instant::now() + Duration::from_secs(20));
            assert!(watch.latest().transparency.is_some(), "round {round}");
        }
    }

    #[test]
    fn asking_never_waits_and_a_watch_stops_within_its_limit() {
        let begun = Instant::now();
        // No window by this name: what is asked of it stays unknown.
        let mut watch = EffectsWatch::start(WindowHandle::for_test(0)).expect("a thread");
        let _ = watch.latest();
        watch.read_again(false);
        assert!(begun.elapsed() < Duration::from_secs(3), "a caller waits on nothing");
        watch.signal_stop();
        watch.finish_by(Instant::now() + Duration::from_secs(20));
        println!("glass signals with no window: {:?}", watch.latest());
    }
}
