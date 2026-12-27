//! The history's store as Hexway hosts it: its worker runs from the first time
//! Hexboard's file says to record until Hexway ends, and the right to record
//! is held only while a watch may run. Captures are handed over one batch at a
//! time. A worker that ended, and a right another Hexway holds, are tried
//! again after a while.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::history_clock::Moment;
use super::store_worker::StoreWorker;
use super::watch_host::HexboardSide;
use crate::app::quit_bound::StopBudget;
use crate::app::workers::WorkerSpawnError;
use crate::config::HexboardSettings;
use crate::hexboard::Limits;
use crate::platform::WatchRules;

const RETRY_AFTER: Duration = Duration::from_secs(30);

/// What the store's answers ask of the app.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct StoreAsks {
    /// The right to record was given: the watch may start.
    pub(super) granted: bool,
    /// Captures waiting may be handed over.
    pub(super) free: bool,
    /// The index's timer starts with this wait.
    pub(super) arm: Option<Duration>,
    /// The index holds everything: its timer stops.
    pub(super) disarm: bool,
}

/// How much `settings` let the history hold.
pub(super) fn limits_of(settings: &HexboardSettings) -> Limits {
    Limits {
        max_items: settings.max_items,
        max_age_days: settings.max_age_days,
        max_total_bytes: u64::from(settings.max_total_mb) << 20,
    }
}

impl HexboardSide {
    /// Have the store's worker running, started by `start`. Returns whether
    /// this started it.
    pub(super) fn open_store(
        &mut self,
        now: Instant,
        start: impl FnOnce() -> Result<StoreWorker, WorkerSpawnError>,
    ) -> bool {
        // A copy asks before it so much as reads what is kept.
        if self.quitting || !self.is_added() || self.asks_first() || self.store.is_some() || self.retry_at.is_some_and(|at| now < at) {
            return false;
        }
        match start() {
            Ok(store) => self.store = Some(store),
            Err(error) => {
                eprintln!("hexway: the clipboard history is not kept: {error}");
                self.retry_at = Some(now + RETRY_AFTER);
            }
        }
        self.store.is_some()
    }

    /// Whether a watch may run under `rules`: once the right to record is held,
    /// which is asked for here and given up when there are none. The captures
    /// already handed over follow them too.
    pub(super) fn may_record(&mut self, rules: Option<&WatchRules>, at: Moment) -> bool {
        !self.quitting && self.store.as_mut().is_some_and(|store| store.may_record(rules, at))
    }

    /// The limits set are `limits`: the question about them follows, also
    /// while nothing is recorded.
    pub(super) fn follow_limits(&mut self, limits: Limits, at: Moment) {
        if let Some(store) = self.store.as_mut().filter(|_| !self.quitting) {
            store.follow_limits(limits, at);
        }
    }

    /// Hand the captures waiting to the store, unless it is still busy with
    /// others: they wait in the watch, whose queue is bounded.
    pub(super) fn hand_over(&mut self, limits: Limits, at: Moment) {
        if self.store.as_ref().is_some_and(|store| !store.is_busy()) {
            self.hand_over_all(limits, at);
        }
    }

    fn hand_over_all(&mut self, limits: Limits, at: Moment) {
        if let (Some(watch), Some(store)) = (&self.watch, &mut self.store) {
            let taken = watch.take_captures();
            if taken.dropped > 0 {
                eprintln!(
                    "hexway: {} copies are not in the clipboard history: too many came at once, or they could not be read",
                    taken.dropped
                );
            }
            self.withheld = taken.withheld.or(self.withheld);
            store.ingest(taken.captures, limits, at);
        }
    }

    /// Take the store's answers.
    pub(super) fn take_news(&mut self, now: Instant) -> StoreAsks {
        let mut asks = StoreAsks::default();
        let Some(store) = &mut self.store else {
            return asks;
        };
        let news = store.news();
        asks.granted = news.right == Some(true);
        asks.free = news.free;
        if let Some((serial, content)) = news.unsealed {
            self.take_unsealed(serial, content);
        }
        self.board.looks.extend(news.looks);
        self.acted.extend(news.acted);
        self.too_large = news.too_large.or(self.too_large);
        if news.right == Some(false) {
            self.retry_at = Some(now + RETRY_AFTER);
        }
        if let Some((model, save_in)) = news.list {
            self.model = Some(model);
            asks.arm = save_in.filter(|_| !self.save_armed);
            asks.disarm = save_in.is_none() && self.save_armed;
            self.save_armed = save_in.is_some();
        }
        asks
    }

    /// The index's timer fired: what the index does not hold is written.
    pub(super) fn save_history(&mut self, at: Moment) {
        self.save_armed = false;
        if let Some(store) = &self.store {
            store.save(at);
        }
    }

    /// Hexboard was removed while Hexway runs: the store ends as a quit ends
    /// it, a held delete done and the index written, without waiting. Its
    /// worker is let go once it ended (`store_retry_due`).
    pub(super) fn close_removed(&mut self, at: Moment) {
        self.end_hold(at);
        self.paste = None;
        self.release();
        if let Some(writer) = self.writer.take() {
            writer.let_go();
        }
        self.signal_store_stop(at);
    }

    /// Whether the store, or the right to record, is due another try. A
    /// worker that ended is let go here, and its watch with it.
    pub(super) fn store_retry_due(&mut self, now: Instant) -> bool {
        if !self.quitting && self.store.as_ref().is_some_and(StoreWorker::has_ended) {
            if !self.is_added() {
                (self.store, self.model, self.retry_at) = (None, None, None);
                return false;
            }
            eprintln!("hexway: the clipboard history's worker ended; it starts again in a while");
            self.release();
            self.store = None;
            self.retry_at = Some(now + RETRY_AFTER);
        }
        let due = !self.quitting && self.retry_at.is_some_and(|at| now >= at);
        if due {
            self.retry_at = None;
        }
        due
    }

    /// A quit began: the copies made before it are handed over though the store
    /// may still be busy with others, the watch ends, and the store writes and
    /// stops. Two batches at most are then in memory, as when one is stored
    /// while another waits, and each is no more than the watch's queue holds.
    pub(super) fn end_for_quit(&mut self, limits: Limits, at: Moment) {
        if !self.quitting {
            self.hand_over_all(limits, at);
        }
        self.end_hold(at);
        self.end_watch_for_quit();
        self.signal_store_stop(at);
    }

    pub(super) fn signal_store_stop(&self, at: Moment) {
        if let Some(store) = &self.store {
            store.signal_stop(at);
        }
    }

    /// Wait for the store's last writes, as a writer of what the person made.
    pub(in crate::app::state) fn finish_store(&mut self, budget: &mut StopBudget) {
        if let Some(store) = &mut self.store {
            store.finish(budget);
        }
    }
}
