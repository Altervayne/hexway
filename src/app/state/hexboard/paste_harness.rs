//! What the tests of a paste share: a fake desktop, a fake clipboard thread
//! and a scratch store. Nothing here reads a window or presses a key.

use super::paste::{Desk, PasteEnd, PasteReport, PasteTarget};
use super::store_worker::StoreWorker;
use super::test_captures::{NOW, at, folder, items, recording, take, text};
use super::watch_host::{HexboardSide, Watching};
use crate::config::scratch::ScratchDirectory;
use crate::hexboard::NotPasted;
use crate::platform::{Captures, ForeignWindow, Foreground, PasteRefused, WatchRules, WriteAnswer, WriteFailure, WriteOrder};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

pub(super) const TARGET: isize = 7;
pub(super) const OTHER: isize = 8;
/// The clipboard's number as an item is picked, and with that item on it.
pub(super) const PICKED: u32 = 20;
pub(super) const WRITTEN: u32 = 25;

pub(super) struct FakeDesk {
    pub(super) front: Cell<Foreground>,
    pub(super) alive: Cell<bool>,
    pub(super) win_held: Cell<bool>,
    pub(super) sequence: Cell<u32>,
    pub(super) answer: Cell<Result<(), PasteRefused>>,
    /// The windows given the focus back, and the ones V was pressed for.
    pub(super) handed_back: RefCell<Vec<isize>>,
    pub(super) pressed: RefCell<Vec<isize>>,
}

impl Desk for FakeDesk {
    fn front(&self) -> Foreground {
        self.front.get()
    }
    fn is_alive(&self, _window: ForeignWindow) -> bool {
        self.alive.get()
    }
    fn win_held(&self) -> bool {
        self.win_held.get()
    }
    fn sequence(&self) -> u32 {
        self.sequence.get()
    }
    fn hand_back(&self, window: ForeignWindow) {
        self.handed_back.borrow_mut().push(window.bits());
    }
    fn press(&self, window: ForeignWindow) -> Result<(), PasteRefused> {
        self.pressed.borrow_mut().push(window.bits());
        self.answer.get()
    }
}

/// What a fake clipboard thread was asked, and what it will answer.
#[derive(Default)]
pub(super) struct Thread {
    pub(super) orders: RefCell<Vec<WriteOrder>>,
    pub(super) answers: RefCell<Vec<WriteAnswer>>,
    pub(super) let_go: Cell<bool>,
    pub(super) paused: Cell<bool>,
    pub(super) failed: Cell<bool>,
}

pub(super) struct Writing(pub(super) Rc<Thread>);

impl Watching for Writing {
    fn follow_rules(&self, rules: WatchRules) {
        self.0.paused.set(rules.paused);
    }
    fn has_failed(&self) -> bool {
        self.0.failed.get()
    }
    fn let_go(self: Box<Self>) {
        self.0.let_go.set(true);
    }
    fn look(&self) {}
    fn take_captures(&self) -> Captures {
        Captures::default()
    }
    fn write(&self, order: WriteOrder) {
        self.0.orders.borrow_mut().push(order);
    }
    fn take_written(&self) -> Vec<WriteAnswer> {
        self.0.answers.take()
    }
    fn signal_stop(&self) {}
    fn finish_by(&mut self, _deadline: Instant) {}
}

/// A side whose store holds "one" then "two", with a watch.
pub(super) struct Host {
    pub(super) side: HexboardSide,
    pub(super) desk: FakeDesk,
    pub(super) thread: Rc<Thread>,
    pub(super) signals: Receiver<()>,
    /// The items, newest first.
    pub(super) ids: Vec<u64>,
    pub(super) start: Instant,
    pub(super) _scratch: ScratchDirectory,
}

impl Host {
    pub(super) fn new(name: &str) -> Host {
        let scratch = ScratchDirectory::new(name);
        let mut keeper = recording(&folder(&scratch));
        take(&mut keeper, text("one"), NOW);
        take(&mut keeper, text("two"), NOW + 1);
        let ids = items(&keeper).iter().map(|item| item.id).collect();
        let (notify, signals) = channel();
        let store = StoreWorker::spawn(move || keeper, move || {
            let _ = notify.send(());
        });
        let thread = Rc::new(Thread::default());
        let mut side = HexboardSide { watch: Some(Box::new(Writing(Rc::clone(&thread)))), ..HexboardSide::default() };
        assert!(side.open_store(Instant::now(), || store));
        let desk = FakeDesk {
            front: Cell::new(Foreground::Hexway),
            alive: Cell::new(true),
            win_held: Cell::new(false),
            sequence: Cell::new(PICKED),
            answer: Cell::new(Ok(())),
            handed_back: RefCell::default(),
            pressed: RefCell::default(),
        };
        let mut host = Host { side, desk, thread, signals, ids, start: Instant::now(), _scratch: scratch };
        host.answered();
        host
    }

    /// Take the store's next answer.
    pub(super) fn answered(&mut self) {
        self.signals.recv_timeout(Duration::from_secs(30)).expect("the store answers");
        self.side.take_news(Instant::now());
    }

    pub(super) fn target(&mut self, elevated: bool) {
        self.side.paste_target = Some(PasteTarget { window: ForeignWindow::for_test(TARGET, 1), elevated });
    }

    pub(super) fn pick(&mut self, id: u64, plain: bool) {
        self.start = Instant::now();
        self.desk.sequence.set(PICKED);
        self.side.begin_paste(id, plain, &self.desk, self.start).expect("begins");
    }

    /// Pick the oldest item for the target, up to its order.
    pub(super) fn pick_to_order(&mut self, elevated: bool) {
        self.target(elevated);
        self.pick(self.ids[1], false);
        self.order();
    }

    pub(super) fn order(&mut self) {
        self.answered();
        self.side.order_write(|| panic!("the watch writes"));
    }

    /// The clipboard's thread answers its last order.
    pub(super) fn write_ends(&mut self, result: Result<u32, WriteFailure>) {
        let order = self.thread.orders.borrow().last().map(|order| (order.serial, order.item)).expect("ordered");
        self.thread.answers.borrow_mut().push(WriteAnswer { serial: order.0, item: order.1, result });
        self.desk.sequence.set(result.unwrap_or(PICKED));
        self.side.take_written(at(NOW + 9));
    }

    /// A look `after` milliseconds past the pick.
    pub(super) fn step(&mut self, after: u64) -> Option<PasteReport> {
        self.side.step_paste(&self.desk, self.start + Duration::from_millis(after))
    }

    pub(super) fn pressed(&self) -> usize {
        self.desk.pressed.borrow().len()
    }

    pub(super) fn listed(&self) -> Vec<u64> {
        self.side.model.as_ref().expect("read").listed.items().iter().map(|item| item.id).collect()
    }
}

pub(super) fn copied(report: Option<PasteReport>) -> NotPasted {
    match report {
        Some(PasteReport { end: PasteEnd::Copied(reason), .. }) => reason,
        other => panic!("{other:?}"),
    }
}
