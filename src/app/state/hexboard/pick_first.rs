//! A pick goes ahead of the looks waiting: whoever chose an item waits for it,
//! and a preview can come after. The worker's requests are served in order, so
//! a pick takes the turn of the first look waiting, and that look takes the
//! pick's.

// -- Std Imports --
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

// -- Crate Imports --
use super::copy_writer::{NotReady, Unsealed};
use super::history_keeper::HistoryKeeper;
use super::look_worker::LookOrder;

/// The content of `id`, or its text alone when `plain`, to be read unless
/// `until` has passed; the answer names `serial`.
pub(super) struct Pick {
    pub(super) serial: u64,
    pub(super) id: u64,
    pub(super) plain: bool,
    pub(super) until: Instant,
}

/// The content asked for by the ask of that number.
pub(super) type UnsealAnswer = (u64, Result<Unsealed, NotReady>);

/// The turns of the store's worker.
pub(super) type Turns = PickFirst<Pick, LookOrder>;

/// The picks asked for and not served yet, shared with who asks.
pub(super) type Picks<Pick> = Arc<Mutex<VecDeque<Pick>>>;

/// What a turn is spent on.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Turn<Pick, Look> {
    Pick(Pick),
    Look(Look),
}

impl Turn<Pick, LookOrder> {
    /// Serve it; a pick is answered here, a look by the worker it goes to.
    pub(super) fn serve(self, keeper: &mut HistoryKeeper, hurry: &AtomicBool) -> Option<UnsealAnswer> {
        match self {
            Turn::Pick(Pick { serial, id, plain, until }) => {
                let late = hurry.load(Ordering::SeqCst) || Instant::now() >= until;
                Some((serial, if late { Err(NotReady::Late) } else { keeper.unseal(id, plain) }))
            }
            Turn::Look(order) => {
                order.serve(keeper);
                None
            }
        }
    }
}

pub(super) struct PickFirst<Pick, Look> {
    picks: Picks<Pick>,
    /// The looks whose turn a pick took.
    put_off: VecDeque<Look>,
}

impl<Pick, Look> PickFirst<Pick, Look> {
    pub(super) fn new(picks: Picks<Pick>) -> PickFirst<Pick, Look> {
        PickFirst { picks, put_off: VecDeque::new() }
    }

    fn waiting(&self) -> Option<Pick> {
        self.picks.lock().unwrap_or_else(PoisonError::into_inner).pop_front()
    }

    /// The turn of `look` came.
    pub(super) fn at_look(&mut self, look: Look) -> Turn<Pick, Look> {
        match self.waiting() {
            Some(pick) => {
                self.put_off.push_back(look);
                Turn::Pick(pick)
            }
            None => Turn::Look(look),
        }
    }

    /// The turn of a pick came: it is served, or the look it went ahead of.
    pub(super) fn at_pick(&mut self) -> Option<Turn<Pick, Look>> {
        self.waiting().map(Turn::Pick).or_else(|| self.put_off.pop_front().map(Turn::Look))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PickFirst, Picks, Turn};

    #[test]
    fn a_pick_goes_ahead_of_every_look_waiting_and_none_is_lost() {
        let picks = Picks::<u8>::default();
        let mut order = PickFirst::new(picks.clone());
        assert_eq!(order.at_look('a'), Turn::Look('a'));
        picks.lock().unwrap().push_back(1);
        assert_eq!(order.at_look('b'), Turn::Pick(1));
        assert_eq!(order.at_look('c'), Turn::Look('c'));
        assert_eq!(order.at_pick(), Some(Turn::Look('b')));
        picks.lock().unwrap().push_back(2);
        assert_eq!((order.at_pick(), order.at_pick()), (Some(Turn::Pick(2)), None));
    }
}
