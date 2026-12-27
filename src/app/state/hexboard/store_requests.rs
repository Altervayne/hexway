//! What the store's worker is asked, and how it serves each ask over the
//! history it keeps.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::time::Duration;

// -- Crate Imports --
use super::history_clock::Moment;
use super::history_keeper::{HistoryKeeper, Terms};
use super::history_model::HistoryModel;
use super::look_worker::LookOrder;
use super::person_acts::{ActOutcome, LeftCopy, PersonAct};
use super::pick_first::{Turns, UnsealAnswer};
use super::standing_rules::StandingRules;
use crate::hexboard::Limits;
use crate::platform::Capture;

pub(super) enum StoreRequest {
    /// Read the list.
    Load,
    /// Take the right to record; the answer names `serial`.
    Record {
        serial: u64,
        at: Moment,
    },
    /// Recording stopped.
    Rest {
        at: Moment,
    },
    Ingest {
        captures: Vec<Capture>,
        /// The span of recording they were made in.
        span: u64,
        limits: Limits,
        at: Moment,
    },
    /// The limits set changed, or the right to record did.
    Limits {
        limits: Limits,
        at: Moment,
    },
    /// Serve the pick waiting.
    Pick,
    /// Read what the panel shows of an item.
    Look(LookOrder),
    /// The item `id` was put back on the clipboard.
    Used {
        id: u64,
        at: Moment,
    },
    /// Do what the person asked.
    Act {
        act: PersonAct,
        at: Moment,
    },
    /// Write what the index does not hold yet, then tell `done`.
    Save {
        at: Moment,
        done: Option<Sender<()>>,
    },
}

pub(super) struct StoreAnswer {
    /// Whether the right to record is held, and for which ask.
    pub(super) right: Option<(u64, bool)>,
    /// A batch of captures was taken in.
    pub(super) ingested: bool,
    pub(super) unsealed: Option<UnsealAnswer>,
    pub(super) acted: Option<ActOutcome>,
    /// The last copy left out for its size.
    pub(super) too_large: Option<LeftCopy>,
    pub(super) model: Arc<HistoryModel>,
    pub(super) save_in: Option<Duration>,
}

pub(super) fn serve(
    keeper: &mut HistoryKeeper,
    request: StoreRequest,
    turns: &mut Turns,
    (rules, hurry): (&StandingRules, &AtomicBool),
) -> StoreAnswer {
    let (mut right, mut ingested, mut turn, mut acted) = (None, false, None, None);
    match request {
        StoreRequest::Load => {}
        StoreRequest::Record { serial, at } => right = Some((serial, keeper.take_right(at))),
        StoreRequest::Rest { at } => keeper.rest(at),
        StoreRequest::Ingest { captures, span, limits, at } => {
            keeper.ingest(captures, &Terms { rules: &|| rules.of_span(span), limits, at, hurry });
            ingested = true;
        }
        StoreRequest::Limits { limits, at } => keeper.follow_limits(limits, at),
        StoreRequest::Pick => turn = turns.at_pick(),
        StoreRequest::Look(order) => turn = Some(turns.at_look(order)),
        StoreRequest::Used { id, at } => {
            keeper.note_use(id, at.utc);
            keeper.remodel();
        }
        StoreRequest::Act { act, at } => acted = keeper.act(act, at.utc),
        StoreRequest::Save { at, done } => {
            keeper.settle(at);
            if let Some(done) = done {
                let _ = done.send(());
            }
        }
    }
    let unsealed = turn.and_then(|turn| turn.serve(keeper, hurry));
    let too_large = keeper.too_large.take();
    StoreAnswer { right, ingested, unsealed, acted, too_large, model: keeper.model(), save_in: keeper.save_in() }
}
