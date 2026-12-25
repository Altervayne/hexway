//! What the watch's owner and its thread share, each part behind its own lock
//! and none held for longer than a moment.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

// -- Crate Imports --
use super::queue::CaptureQueue;
use super::rule_history::RuleHistory;
use super::{WatchOrder, WatchRules, WriteAnswer, WriteOrder};

/// What the owner of the watch and its thread share.
#[derive(Default)]
pub(super) struct Shared {
    /// Swapped whole on a change, so the thread holds the lock for a moment
    /// only.
    pub(super) rules: RwLock<Arc<WatchRules>>,
    /// The rules replaced that still judge a copy not looked at.
    pub(super) history: Mutex<RuleHistory>,
    pub(super) orders: Mutex<Vec<WatchOrder>>,
    /// The item to put on the clipboard, the newest asked for.
    pub(super) write: Mutex<Option<WriteOrder>>,
    pub(super) written: Mutex<Vec<WriteAnswer>>,
    pub(super) queue: Mutex<CaptureQueue>,
    pub(super) stopping: AtomicBool,
    /// New rules took captures out of the queue, which may be rendered again.
    pub(super) cleared: AtomicBool,
    /// The bits of the thread's window, zero until it listens.
    pub(super) window: AtomicIsize,
    /// Windows refused the thread what it listens with.
    pub(super) failed: AtomicBool,
}

impl Shared {
    pub(super) fn with_rules(rules: WatchRules) -> Arc<Shared> {
        Arc::new(Shared { rules: RwLock::new(Arc::new(rules)), ..Shared::default() })
    }

    /// The rules in force; none when they cannot be read, and then nothing is
    /// recorded.
    pub(super) fn rules(&self) -> Option<Arc<WatchRules>> {
        self.rules.read().ok().map(|rules| Arc::clone(&rules))
    }

    pub(super) fn stopping(&self) -> bool {
        self.stopping.load(Ordering::SeqCst)
    }

    /// The oldest order not carried out yet.
    pub(super) fn take_order(&self) -> Option<WatchOrder> {
        let mut orders = self.orders.lock().ok()?;
        (!orders.is_empty()).then(|| orders.remove(0))
    }

    pub(super) fn take_write(&self) -> Option<WriteOrder> {
        self.write.lock().ok()?.take()
    }

    pub(super) fn write_waits(&self) -> bool {
        self.write.lock().is_ok_and(|write| write.is_some())
    }
}
