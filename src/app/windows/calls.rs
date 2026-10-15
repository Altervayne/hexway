//! Calls for the person, kept per window: an app's progress error or pause
//! the person has not seen, and a window's request for attention. They live
//! with the window, not with any bar, so a button that moves to another bar
//! never calls twice. A call begins when a window not in front enters the
//! state, a window behind one of Hexway's own surfaces counting as not in
//! front; it ends when the window comes forward by any route or the app
//! leaves the state, never with time. A state that comes back within 30 s of
//! its plate going draws its lane only, so an app flapping in and out of it
//! cannot strobe. Each call, and each new request for attention, is handed
//! one breath under a generation of its own, once; a call that begins while
//! the apps answer an ask (a take of the tray role, a restart of Explorer, the
//! end of a lease gap) holds a still plate instead. A call open when the apps
//! are asked again is kept for 30 s as it was, seen or not, so an app that
//! sends it again after the book's grace finds it as it left it, with no
//! breath. Times are milliseconds on whatever clock the caller keeps.

// -- Crate Imports --
use super::model::{WindowEntry, WindowModel};
use crate::platform::ForeignWindow;
use crate::tray::{ProgressState, REPLAY_GRACE};
use crate::ui::{CallKind, CallShown};

/// How long after a state's plate goes the same state draws its lane only.
pub(in crate::app) const FLAP_QUIET: u64 = 30_000;
/// How long after an ask the calls that begin are answers: the book's grace,
/// and the longest the tray waits before it hands a book over.
pub(in crate::app) const ANSWERS_FOR: u64 = REPLAY_GRACE + 1000;
/// How long a call open at a re-ask is kept for its app to send it again.
pub(in crate::app) const KEPT_FOR: u64 = 30_000;

/// One progress state's call on a window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct StateCall {
    /// The app shows the state.
    on: bool,
    /// Its plate shows: not yet seen, and not held back as a flap.
    unseen: bool,
    /// When its plate last went.
    gone_at: Option<u64>,
    /// When a re-ask found it open: dropped by the book's grace, it is held
    /// as it was, seen or not, until its app sends it again.
    kept: Option<u64>,
}

impl StateCall {
    /// The plate goes at `now`, seen or left.
    fn close(&mut self, now: u64) {
        if std::mem::take(&mut self.unseen) {
            self.gone_at = Some(now);
        }
    }

    /// The app shows the state, `on` or not, at `now`. Returns whether a
    /// new call began and shows its plate.
    fn follow(&mut self, on: bool, in_front: bool, now: u64) -> bool {
        let kept = self.kept.filter(|from| now.saturating_sub(*from) < KEPT_FOR);
        self.kept = kept;
        let mut began = false;
        if on && !self.on {
            if kept.is_some() {
                self.kept = None;
            } else {
                let flapping = self.gone_at.is_some_and(|gone| now.saturating_sub(gone) < FLAP_QUIET);
                self.unseen = !in_front && !flapping;
                began = self.unseen;
            }
        } else if !on && kept.is_none() {
            self.close(now);
        } else if on && kept.is_some_and(|from| now.saturating_sub(from) >= ANSWERS_FOR) {
            // Still shown once the answers are in: it was sent again.
            self.kept = None;
        }
        self.on = on;
        began
    }

    /// It shows its plate.
    fn shows(self) -> bool {
        self.on && self.unseen
    }
}

/// What calls for the person on one window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct WindowCalls {
    error: StateCall,
    paused: StateCall,
    /// Whether the window wanted attention, and when it last came forward,
    /// as last followed.
    attention: bool,
    forward: u64,
    /// The breath not yet handed to a bar.
    due: Option<u64>,
    /// A call began while the bar was calm.
    in_calm: bool,
}

/// The moment calls are followed at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct CallMoment {
    pub(in crate::app) now: u64,
    /// The apps answer an ask: a call that begins holds still.
    pub(in crate::app) answering: bool,
    /// Quiet mode, presenting or Focus calms the bar.
    pub(in crate::app) calm: bool,
    /// One of Hexway's own surfaces is in front: every window is behind it.
    pub(in crate::app) hexway_in_front: bool,
}

/// What a window shows the calls when they are followed.
#[derive(Clone, Copy, Debug)]
struct CallFacts {
    state: Option<ProgressState>,
    attention: bool,
    last_active: u64,
    in_front: bool,
}

impl WindowCalls {
    /// Follow the window's `facts` at `moment`, a new breath taking the next
    /// generation from `breaths`.
    fn follow(&mut self, facts: CallFacts, moment: CallMoment, breaths: &mut u64) {
        let now = moment.now;
        if facts.last_active != self.forward {
            self.error.close(now);
            self.paused.close(now);
        }
        self.forward = facts.last_active;
        let error = self.error.follow(facts.state == Some(ProgressState::Error), facts.in_front, now);
        let paused = self.paused.follow(facts.state == Some(ProgressState::Paused), facts.in_front, now);
        let began = error || paused;
        let asked = facts.attention && !self.attention;
        self.attention = facts.attention;
        self.in_calm |= began && moment.calm;
        if (began && !moment.answering) || asked {
            *breaths += 1;
            self.due = Some(*breaths);
        }
    }

    /// An error or a pause shows its plate.
    pub(in crate::app) fn unseen(&self) -> bool {
        self.error.shows() || self.paused.shows()
    }

    /// The first call the window makes, in order, its button's lane showing
    /// `lane`: a state's plate shows only over its own lane, so the plate
    /// never shows without the lane's shape.
    fn kind(&self, attention: bool, lane: Option<ProgressState>) -> Option<CallKind> {
        let shows = |call: StateCall, state: ProgressState| call.shows() && lane == Some(state);
        if shows(self.error, ProgressState::Error) {
            Some(CallKind::Error)
        } else if attention {
            Some(CallKind::Attention)
        } else if shows(self.paused, ProgressState::Paused) {
            Some(CallKind::Paused)
        } else {
            None
        }
    }
}

/// The call a slot of `entries` shows, its lane showing `lane`: the first
/// kind in order among its windows, and the newest breath handed to a window
/// making one.
pub(in crate::app) fn group_call(entries: &[&WindowEntry], lane: Option<ProgressState>) -> Option<CallShown> {
    entries
        .iter()
        .filter_map(|entry| {
            let kind = entry.calls.kind(entry.attention, lane)?;
            Some(CallShown { kind, breath: entry.calls.due })
        })
        .reduce(|held, call| CallShown { kind: held.kind.min(call.kind), breath: held.breath.max(call.breath) })
}

/// How many listed windows call for the person with no button on any bar,
/// each counted once: Start's mark says so.
pub(in crate::app) fn unseen_without_button(entries: &[WindowEntry], has_button: impl Fn(isize) -> bool) -> usize {
    entries
        .iter()
        .filter(|entry| entry.is_listed() && (entry.attention || entry.calls.unseen()))
        .filter(|entry| !has_button(entry.bits()))
        .count()
}

impl WindowModel {
    /// Follow every window's calls at `moment`, `state_of` naming the
    /// progress state its app shows; a new breath takes the next generation
    /// from `breaths`.
    pub(in crate::app) fn follow_calls(
        &mut self,
        state_of: impl Fn(&WindowEntry) -> Option<ProgressState>,
        moment: CallMoment,
        breaths: &mut u64,
    ) {
        let active = self.active().map(WindowEntry::bits).filter(|_| !moment.hexway_in_front);
        for entry in &mut self.entries {
            let facts = CallFacts {
                state: state_of(entry),
                attention: entry.attention,
                last_active: entry.last_active,
                in_front: active == Some(entry.bits()),
            };
            entry.calls.follow(facts, moment, breaths);
        }
    }

    /// Every breath due went to the bars: none is handed again.
    pub(in crate::app) fn hand_breaths(&mut self) {
        for entry in &mut self.entries {
            entry.calls.due = None;
        }
    }

    /// The apps were asked again at `now`: every call open now is kept as it
    /// is, seen or not, for its app to send again after the book's grace.
    pub(in crate::app) fn keep_calls(&mut self, now: u64) {
        for entry in &mut self.entries {
            for call in [&mut entry.calls.error, &mut entry.calls.paused] {
                if call.on {
                    call.kept = Some(now);
                }
            }
        }
    }

    /// Forget every progress call and every flap: the tray role was given
    /// back, and the next take's answers start over.
    pub(in crate::app) fn forget_calls(&mut self) {
        for entry in &mut self.entries {
            let calls = &mut entry.calls;
            (calls.error, calls.paused) = (StateCall::default(), StateCall::default());
        }
    }

    /// The calm ended: the windows whose call began during it and still
    /// shows, to be named; the next calm starts with none.
    pub(in crate::app) fn end_calm_calls(&mut self) -> Vec<ForeignWindow> {
        let mut named = Vec::new();
        for entry in &mut self.entries {
            if std::mem::take(&mut entry.calls.in_calm) && entry.calls.unseen() {
                named.push(entry.window());
            }
        }
        named
    }
}
