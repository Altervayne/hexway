//! Ending the watch, its thread idle or held by another program. The order
//! of events is what is proven; every wait here is far longer than any of
//! them takes.

// -- Std Imports --
use std::cell::Cell;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::fake_clipboard::{Call, FakeClipboard};
use super::owner::Origin;
use super::source::ClipboardFormat;
use super::watch_loop::{ChangeWait, Woken, watch_clipboard};
use super::{ClipboardWatch, Shared, WatchOrder, WatchRules};

const PATIENCE: Duration = Duration::from_secs(120);

/// One change, then nothing until the stop.
struct OneChange<'a> {
    shared: &'a Shared,
    changed: Cell<bool>,
}

impl ChangeWait for OneChange<'_> {
    fn wait(&self, limit: Option<Duration>) -> Woken {
        if limit.is_some() {
            return Woken::TimedOut;
        }
        if !self.changed.replace(true) {
            return Woken::Changed;
        }
        while !self.shared.stopping() {
            std::thread::sleep(Duration::from_millis(5));
        }
        Woken::Stopped
    }
}

struct Held {
    watch: ClipboardWatch,
    /// Hears of each read as it begins.
    began: Receiver<()>,
    /// Dropped to let every read end.
    release: Sender<()>,
    /// The clipboard's calls, the captures left and the wakes, as the thread
    /// ends.
    ended: Receiver<(Vec<Call>, usize, usize)>,
}

/// A watch over a fake clipboard whose reads wait for the test.
fn watch_held_in_a_read() -> Held {
    let (began_sender, began) = channel();
    let (release, released) = channel::<()>();
    let (ended_sender, ended) = channel();
    let rules = WatchRules { keep_rich: true, most_item_bytes: 1000, ..WatchRules::default() };
    let watch = ClipboardWatch::on_thread(rules, move |shared| {
        let mut clipboard = FakeClipboard::with_text("a b").offering(ClipboardFormat::Html, b"<b>");
        clipboard.copy_anew();
        clipboard.on_read = Some(Box::new(move |_| {
            let _ = began_sender.send(());
            let _ = released.recv();
        }));
        let changes = OneChange { shared: &shared, changed: false.into() };
        let wakes = Cell::new(0);
        watch_clipboard(&shared, (&clipboard, &clipboard), &changes, &|_| wakes.set(wakes.get() + 1), (1, Origin::default()));
        let left = shared.queue.lock().unwrap().take().captures.len();
        let _ = ended_sender.send((clipboard.calls(), left, wakes.get()));
    });
    Held { watch: watch.expect("the thread starts"), began, release, ended }
}

#[test]
fn a_drop_ends_while_a_read_is_still_held_and_the_read_leaves_nothing() {
    let Held { watch, began, release, ended } = watch_held_in_a_read();
    began.recv_timeout(PATIENCE).expect("the read begins");
    let (dropped_sender, dropped) = channel();
    let dropping = std::thread::spawn(move || {
        drop(watch);
        let _ = dropped_sender.send(());
    });
    // Nothing has released the read yet: a drop that waited for it would
    // never answer.
    dropped.recv_timeout(PATIENCE).expect("the drop ends with the read still held");
    assert!(ended.try_recv().is_err(), "the thread is still in its read");
    dropping.join().unwrap();
    drop(release);
    let (calls, left, _) = ended.recv_timeout(PATIENCE).expect("the thread ends on its own");
    assert_eq!(calls, [Call::Open, Call::Read(ClipboardFormat::Text, 2000), Call::Close], "closed, with no further read");
    assert_eq!(left, 0);
}

#[test]
fn an_idle_watch_is_joined_and_its_capture_is_taken_first() {
    let Held { mut watch, began, release, ended } = watch_held_in_a_read();
    began.recv_timeout(PATIENCE).expect("the read begins");
    drop(release);
    let deadline = Instant::now() + PATIENCE;
    let taken = loop {
        let taken = watch.take_captures();
        if !taken.captures.is_empty() || Instant::now() > deadline {
            break taken;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!((taken.captures.len(), taken.dropped), (1, 0));
    watch.signal_stop();
    assert!(watch.finish_by(Instant::now() + PATIENCE), "joined");
    assert!(ended.try_recv().is_ok(), "the thread had ended");
}

#[test]
fn an_order_waits_once_and_new_rules_replace_the_old() {
    let watch = ClipboardWatch::on_thread(WatchRules::default(), |_: Arc<Shared>| {}).expect("the thread starts");
    watch.order(WatchOrder::Look);
    watch.order(WatchOrder::Look);
    assert_eq!(watch.shared.take_order(), Some(WatchOrder::Look));
    assert_eq!(watch.shared.take_order(), None);
    assert!(!watch.shared.rules().unwrap().paused);
    watch.set_rules(WatchRules { paused: true, ..WatchRules::default() });
    assert!(watch.shared.rules().unwrap().paused);
}

#[test]
fn a_watch_let_go_waits_for_nothing_and_delivers_nothing_beside_a_new_one() {
    let old = watch_held_in_a_read();
    old.began.recv_timeout(PATIENCE).expect("the read begins");
    // Nothing has released the read: a wait for the thread would last as long
    // as a drop's, and it is still running after.
    old.watch.let_go();
    assert!(old.ended.try_recv().is_err(), "the thread is still in its read");
    let new = watch_held_in_a_read();
    new.began.recv_timeout(PATIENCE).expect("the new watch reads at once");
    drop(old.release);
    let (_, left, wakes) = old.ended.recv_timeout(PATIENCE).expect("the thread ends on its own");
    assert_eq!((left, wakes), (0, 0), "nothing queued, nobody woken");
    drop(new.release);
    let deadline = Instant::now() + PATIENCE;
    while new.watch.take_captures().captures.is_empty() {
        assert!(Instant::now() < deadline, "the new watch has its own capture");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_capture_waiting_as_the_watch_is_let_go_is_gone() {
    let Held { watch, began, release, ended } = watch_held_in_a_read();
    began.recv_timeout(PATIENCE).expect("the read begins");
    drop(release);
    let shared = Arc::clone(&watch.shared);
    let deadline = Instant::now() + PATIENCE;
    while shared.queue.lock().unwrap().is_empty() {
        assert!(Instant::now() < deadline, "the capture is queued");
        std::thread::sleep(Duration::from_millis(5));
    }
    watch.let_go();
    let (_, left, _) = ended.recv_timeout(PATIENCE).expect("the thread ends on its own");
    assert_eq!(left, 0);
}
