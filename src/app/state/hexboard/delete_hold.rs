//! A deleted item while it can still be put back: it has left the panel, and
//! its files go once the time for the Undo is up, the panel closes, another
//! removal comes or Hexway ends. An erasure the store could not take, its
//! worker having ended, waits for the next worker.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::history_clock::Moment;
use super::person_acts::PersonAct;
use super::watch_host::HexboardSide;
use crate::app::state::undo_clock::UndoClock;

/// The item deleted last.
#[derive(Clone, Copy, Debug)]
pub(super) struct HeldDelete {
    id: u64,
    /// How often it had been copied: one copied again since is not deleted.
    copies: u32,
    clock: UndoClock,
}

impl HeldDelete {
    fn act(&self) -> PersonAct {
        PersonAct::Delete { id: self.id, copies: self.copies }
    }
}

/// What the panel's removals wait for.
#[derive(Default)]
pub(super) struct Removals {
    held: Option<HeldDelete>,
    /// Erasures no worker took yet.
    unsent: Vec<PersonAct>,
}

impl HexboardSide {
    /// Have the store do `act`. Returns whether it takes it; an erasure it
    /// does not is kept for its next worker.
    pub(super) fn act(&mut self, act: PersonAct, at: Moment) -> bool {
        let taken = self.store.as_ref().is_some_and(|store| store.act(act.clone(), at));
        if !taken && matches!(act, PersonAct::Delete { .. } | PersonAct::DeleteFrom(_)) {
            self.removals.unsent.push(act);
        }
        taken
    }

    /// A new worker runs: it gets what the one before did not.
    pub(super) fn send_unsent(&mut self, at: Moment) {
        for act in std::mem::take(&mut self.removals.unsent) {
            self.act(act, at);
        }
        if let (Some(held), Some(store)) = (&self.removals.held, &self.store) {
            store.hold(Some(held.act()));
        }
    }

    /// The item `id`, copied `copies` times, was deleted: hold it for its
    /// Undo. The one held before goes now.
    pub(super) fn hold_delete(&mut self, (id, copies): (u64, u32), now: Instant, at: Moment) {
        self.end_hold(at);
        let held = HeldDelete { id, copies, clock: UndoClock::new(now) };
        if let Some(store) = &self.store {
            store.hold(Some(held.act()));
        }
        self.removals.held = Some(held);
    }

    /// The deleted item is not to go after all. Returns which it was.
    pub(super) fn undo_delete(&mut self) -> Option<u64> {
        let held = self.removals.held.take()?;
        if let Some(store) = &self.store {
            store.hold(None);
        }
        Some(held.id)
    }

    /// Erase the item held, now.
    pub(super) fn end_hold(&mut self, at: Moment) {
        let Some(held) = self.removals.held.take() else {
            return;
        };
        self.act(held.act(), at);
        if let Some(store) = &self.store {
            store.hold(None);
        }
    }

    /// Count the hold down to `now`, unless the pointer is `resting` on its
    /// line; the item goes once its time is up.
    pub(super) fn step_hold(&mut self, now: Instant, resting: bool, at: Moment) {
        if self.removals.held.as_mut().is_some_and(|held| held.clock.count(now, resting)) {
            self.end_hold(at);
        }
    }

    /// The share left of the time for the Undo, while there is one.
    pub(super) fn undo_share(&self) -> Option<f32> {
        self.removals.held.as_ref().map(|held| held.clock.share())
    }
}
