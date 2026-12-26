//! The store's worker as Hexway hosts it, over a fake watch and a scratch
//! store: the right to record, one batch at a time, and the last writes.

use super::store_host::StoreAsks;
use super::store_worker::StoreWorker;
use super::test_captures::{LIMITS, NOW, at, folder, keeper, recording, rules, store, text};
use super::watch_host::{HexboardSide, Watching};
use crate::app::quit_bound::StopBudget;
use crate::app::settings_writer::FLUSH_TIMEOUT;
use crate::app::workers::WorkerSpawnError;
use crate::config::StoreCondition;
use crate::config::scratch::ScratchDirectory;
use crate::platform::{Capture, Captures, WatchRules, WriteAnswer, WriteOrder};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

type Waiting = Rc<RefCell<Vec<Capture>>>;

/// A watch that only holds captures.
struct Holding(Waiting);

impl Watching for Holding {
    fn follow_rules(&self, rules: WatchRules) {
        if rules.paused {
            self.0.borrow_mut().clear();
        }
    }
    fn has_failed(&self) -> bool {
        false
    }
    fn let_go(self: Box<Self>) {}
    fn look(&self) {}
    fn take_captures(&self) -> Captures {
        Captures { captures: self.0.take(), ..Captures::default() }
    }
    fn write(&self, _order: WriteOrder) {}
    fn take_written(&self) -> Vec<WriteAnswer> {
        Vec::new()
    }
    fn signal_stop(&self) {}
    fn finish_by(&mut self, _deadline: Instant) {}
}

/// A side with its store's worker on `folder`, and the worker's signals.
pub(super) struct Host {
    pub(super) side: HexboardSide,
    signals: Receiver<()>,
    waiting: Waiting,
}

impl Host {
    pub(super) fn new(folder: &Path) -> Host {
        let (notify, signals) = channel();
        let mut side = HexboardSide::default();
        let folder = folder.to_owned();
        assert!(side.open_store(Instant::now(), || spawn(folder, move || {
            let _ = notify.send(());
        })));
        Host { side, signals, waiting: Waiting::default() }
    }

    /// Take the store's answers until one is `wanted`.
    pub(super) fn until(&mut self, wanted: impl Fn(&StoreAsks) -> bool) -> StoreAsks {
        loop {
            self.signals.recv_timeout(Duration::from_secs(30)).expect("the worker answers");
            let asks = self.side.take_news(Instant::now());
            if wanted(&asks) {
                return asks;
            }
        }
    }

    pub(super) fn start_recording(&mut self) {
        assert!(!self.side.may_record(Some(&rules()), at(NOW)), "asked first");
        self.until(|asks| asks.granted);
        assert!(self.side.may_record(Some(&rules()), at(NOW)));
        let waiting = Rc::clone(&self.waiting);
        self.side.follow(Some(WatchRules::default()), |_| Ok(Box::new(Holding(waiting))));
    }

    pub(super) fn copy(&self, copied: &str) {
        self.waiting.borrow_mut().push(text(copied));
    }

    pub(super) fn quit(&mut self) {
        self.side.end_for_quit(LIMITS, at(NOW));
        self.side.finish_store(&mut StopBudget::starting(Instant::now(), None));
    }
}

fn spawn(folder: PathBuf, notify: impl Fn() + Send + Sync + 'static) -> Result<StoreWorker, WorkerSpawnError> {
    StoreWorker::spawn(move || keeper(&folder), notify)
}

fn listed(folder: &Path) -> Vec<String> {
    let contents = store(folder).load(NOW);
    assert!(matches!(contents.condition, StoreCondition::Read | StoreCondition::Empty), "{:?}", contents.condition);
    contents.entries.into_iter().map(|entry| entry.item.head).collect()
}

#[test]
fn captures_are_handed_over_one_batch_at_a_time_and_the_index_is_due_after_them() {
    let scratch = ScratchDirectory::new("store_batches");
    let folder = folder(&scratch);
    let mut host = Host::new(&folder);
    host.start_recording();
    host.copy("one");
    host.side.hand_over(LIMITS, at(NOW));
    host.copy("two");
    host.side.hand_over(LIMITS, at(NOW));
    assert_eq!(host.waiting.borrow().len(), 1, "it waits in the watch");
    let asks = host.until(|asks| asks.free);
    assert_eq!((asks.arm, asks.disarm), (Some(Duration::from_secs(2)), false));
    host.side.hand_over(LIMITS, at(NOW));
    assert_eq!(host.until(|asks| asks.free).arm, None, "the timer runs already");
    assert_eq!(host.side.model.as_ref().map(|model| model.listed.items().len()), Some(2));
    host.side.save_history(at(NOW));
    host.until(|_| true);
    assert_eq!(listed(&folder), ["two", "one"]);
    host.quit();
}

#[test]
fn a_quit_keeps_the_copies_still_waiting_writes_the_index_and_records_no_more() {
    let scratch = ScratchDirectory::new("store_quit");
    let folder = folder(&scratch);
    let mut host = Host::new(&folder);
    host.start_recording();
    host.copy("one");
    host.side.hand_over(LIMITS, at(NOW));
    host.copy("two");
    host.quit();
    assert_eq!(listed(&folder), ["two", "one"]);
    assert!(!host.side.may_record(Some(&rules()), at(NOW)) && !host.side.store_retry_due(Instant::now()));
    assert!(recording(&folder).model().listed.items().len() == 2, "the right to record is free again");
}

#[test]
fn a_store_that_never_answers_holds_a_quit_no_longer_than_its_budget() {
    let (gate, held) = channel::<()>();
    let scratch = ScratchDirectory::new("store_stuck");
    let folder = folder(&scratch);
    let stuck = StoreWorker::spawn(
        move || {
            let _ = held.recv();
            keeper(&folder)
        },
        || {},
    );
    let mut side = HexboardSide::default();
    side.open_store(Instant::now(), || stuck);
    let started = Instant::now();
    side.end_for_quit(LIMITS, at(NOW));
    side.finish_store(&mut StopBudget::starting(started, started.checked_sub(Duration::from_secs(60))));
    // Generous: the suite runs in parallel under load.
    assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    drop(gate);
}

#[test]
fn a_right_another_hexway_holds_is_asked_for_again_after_a_while() {
    let scratch = ScratchDirectory::new("store_refused");
    let folder = folder(&scratch);
    let other = recording(&folder);
    let mut host = Host::new(&folder);
    assert!(!host.side.may_record(Some(&rules()), at(NOW)));
    while host.side.retry_at.is_none() {
        host.until(|asks| !asks.granted);
    }
    let now = Instant::now();
    assert!(!host.side.store_retry_due(now));
    assert!(host.side.store_retry_due(now + Duration::from_secs(31)));
    drop(other);
    host.start_recording();
    host.quit();
}

#[test]
fn an_answer_to_an_ask_since_given_up_starts_nothing() {
    let scratch = ScratchDirectory::new("store_stale");
    let mut host = Host::new(&folder(&scratch));
    assert!(!host.side.may_record(Some(&rules()), at(NOW)));
    assert!(!host.side.may_record(None, at(NOW)));
    host.side.save_history(at(NOW));
    // The list, the right, the rest and the save.
    let asks: Vec<StoreAsks> = (0..4)
        .map(|_| {
            host.signals.recv_timeout(Duration::from_secs(30)).expect("answered");
            host.side.take_news(Instant::now())
        })
        .collect();
    assert!(asks.iter().all(|asks| !asks.granted), "{asks:?}");
    assert!(!host.side.may_record(None, at(NOW)));
    host.quit();
}

#[test]
fn a_session_s_end_writes_what_is_owed_before_it_goes_on() {
    let scratch = ScratchDirectory::new("store_session_end");
    let folder = folder(&scratch);
    let mut host = Host::new(&folder);
    host.start_recording();
    host.copy("one");
    host.side.hand_over(LIMITS, at(NOW));
    let save = host.side.store.as_ref().expect("runs").session_end_save(Duration::from_secs(30), || at(NOW));
    save();
    assert_eq!(listed(&folder), ["one"]);
    host.quit();
}

/// A worker whose keeper opens once the sender is dropped or used.
fn gated(folder: PathBuf) -> (std::sync::mpsc::Sender<()>, StoreWorker) {
    let (gate, held) = channel::<()>();
    let open = move || {
        let _ = held.recv();
        recording(&folder)
    };
    (gate, StoreWorker::spawn(open, || {}).expect("starts"))
}

#[test]
fn a_pause_reaches_a_batch_already_handed_over_even_once_recording_goes_on() {
    let scratch = ScratchDirectory::new("store_pause_queued");
    let folder = folder(&scratch);
    for (resumed, kept) in [(false, vec![]), (true, vec!["two".to_owned()])] {
        let (gate, mut worker) = gated(folder.clone());
        worker.may_record(Some(&rules()), at(NOW));
        worker.ingest(vec![text("one")], LIMITS, at(NOW));
        assert!(worker.is_busy());
        worker.may_record(None, at(NOW));
        if resumed {
            worker.may_record(Some(&rules()), at(NOW));
            worker.ingest(vec![text("two")], LIMITS, at(NOW));
        }
        worker.signal_stop(at(NOW));
        drop(gate);
        worker.finish(&mut StopBudget::starting(Instant::now(), None));
        assert_eq!(listed(&folder), kept, "resumed: {resumed}");
    }
}

#[test]
fn a_session_s_end_waits_for_a_stuck_store_no_longer_than_its_limit() {
    let scratch = ScratchDirectory::new("store_session_end_stuck");
    let (gate, worker) = gated(folder(&scratch));
    let started = Instant::now();
    worker.session_end_save(FLUSH_TIMEOUT, || at(NOW))();
    let waited = started.elapsed();
    assert_eq!(FLUSH_TIMEOUT, Duration::from_secs(2));
    // Generous past the limit: the suite runs in parallel under load.
    assert!(waited >= FLUSH_TIMEOUT && waited < Duration::from_secs(10), "{waited:?}");
    drop(gate);
}

#[test]
fn a_worker_that_ended_is_let_go_and_started_again_after_a_while() {
    let mut side = HexboardSide::default();
    let (gone, ended) = channel::<()>();
    let dying = StoreWorker::spawn(
        move || {
            let _gone = gone;
            std::panic::resume_unwind(Box::new("a test's end"))
        },
        || {},
    );
    let now = Instant::now();
    assert!(side.open_store(now, || dying));
    let _ = ended.recv();
    while side.store.is_some() {
        assert!(!side.store_retry_due(now));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!side.open_store(now, || panic!("not yet")));
    assert!(side.store_retry_due(now + Duration::from_secs(31)));
}
