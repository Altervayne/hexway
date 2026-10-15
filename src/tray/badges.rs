//! The badge book: each window's overlay icon and progress, as its app last
//! set them through the taskbar list, owned by the tray thread. A window is
//! named by its handle bits and its process's stamp, so a new process
//! behind the same bits starts a new record. A record with neither part is
//! removed at once, so an empty one never counts toward the caps: dead
//! records are pruned first, then a new window past 32 for its process is
//! refused, then anything new past 256; a change to a record already held
//! always passes.
//!
//! Progress follows the taskbar's own rules: a value with no state is
//! normal, a state keeps the value, the none state removes the progress, and
//! a value while indeterminate turns it normal.
//!
//! When the role is taken again (Explorer restarted, or Hexway's tray came
//! first again after Explorer's held the lease), the apps are asked to send
//! their badges again and the book keeps what it holds for a grace of 2 s:
//! each part an app sends in that time is confirmed, and at its end every
//! part not confirmed goes. One sequence counter orders every change, so the
//! newest overlay of a group is known. Times are milliseconds on whatever
//! clock the caller keeps.

// -- Crate Imports --
use super::admission::{Refusal, RefusalTally};
use super::badge_message::{BadgeMessage, ProgressState};
use super::identity::ProcessStamp;

/// The most badge records one process may hold, and the book in all.
pub(crate) const MOST_BADGES_PER_PROCESS: usize = 32;
pub(crate) const MOST_BADGES: usize = 256;
/// How long a re-ask keeps the parts the apps have not sent again.
pub(crate) const REPLAY_GRACE: u64 = 2000;

/// An overlay icon as the book holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Overlay<P> {
    pub(crate) picture: P,
    pub(crate) sequence: u64,
    /// The re-ask round it was last sent in.
    pub(crate) confirmed: u32,
}

/// A progress as the book holds it: the raw value, 0..=65535.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Progress {
    pub(crate) state: ProgressState,
    pub(crate) value: Option<u16>,
    pub(crate) sequence: u64,
    pub(crate) confirmed: u32,
}

/// One window's badges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BadgeRecord<P> {
    pub(crate) window: isize,
    pub(crate) process: ProcessStamp,
    pub(crate) overlay: Option<Overlay<P>>,
    pub(crate) progress: Option<Progress>,
}

impl<P> BadgeRecord<P> {
    fn is_empty(&self) -> bool {
        self.overlay.is_none() && self.progress.is_none()
    }
}

/// What a change to the book asks of the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BadgeChange {
    /// A window gained its first badge: it shows at once.
    pub(crate) born: bool,
    /// An overlay came, changed or went.
    pub(crate) overlay: bool,
}

impl BadgeChange {
    fn with(self, other: BadgeChange) -> BadgeChange {
        BadgeChange { born: self.born || other.born, overlay: self.overlay || other.overlay }
    }
}

/// Every window's badges, in the order they first came.
pub(crate) struct BadgeBook<P> {
    records: Vec<BadgeRecord<P>>,
    sequence: u64,
    /// The re-ask round, and when its grace ends.
    epoch: u32,
    grace_until: Option<u64>,
    tally: RefusalTally,
    change: Option<BadgeChange>,
}

impl<P> Default for BadgeBook<P> {
    fn default() -> BadgeBook<P> {
        BadgeBook { records: Vec::new(), sequence: 0, epoch: 0, grace_until: None, tally: RefusalTally::default(), change: None }
    }
}

/// One part of a window's badges a message sets.
enum Part<P> {
    Overlay(Option<P>),
    State(Option<ProgressState>),
    Value(u16),
}

impl<P: Clone> BadgeBook<P> {
    pub(crate) fn records(&self) -> &[BadgeRecord<P>] {
        &self.records
    }

    /// The refusals counted since the last take, leaving none.
    pub(crate) fn take_tally(&mut self) -> RefusalTally {
        std::mem::take(&mut self.tally)
    }

    /// Count a message refused before it reached the book.
    pub(crate) fn note_refusal(&mut self, refusal: Refusal) {
        self.tally.note(refusal);
    }

    /// What changed since the last take, leaving nothing.
    pub(crate) fn take_change(&mut self) -> Option<BadgeChange> {
        self.change.take()
    }

    /// Take one decoded message. `owner_of` names the process a window
    /// belongs to while it is a window; `copy_picture` makes the tray's own
    /// copy of an icon handle, and an icon it cannot copy is taken as a
    /// clear and counted.
    pub(crate) fn receive(
        &mut self,
        message: BadgeMessage,
        owner_of: &dyn Fn(isize) -> Option<ProcessStamp>,
        copy_picture: &mut dyn FnMut(u32) -> Option<P>,
    ) -> Result<(), Refusal> {
        let taken = self.take_message(message, owner_of, copy_picture);
        if let Err(refusal) = taken {
            self.tally.note(refusal);
        }
        taken
    }

    /// Remove every record whose window is gone or belongs to another
    /// process now. Returns whether any went.
    pub(crate) fn prune(&mut self, owner_of: &dyn Fn(isize) -> Option<ProcessStamp>) -> bool {
        let before = self.records.len();
        self.records.retain(|record| owner_of(record.window) == Some(record.process));
        let pruned = self.records.len() != before;
        if pruned {
            self.mark(BadgeChange::default());
        }
        pruned
    }

    /// The apps are asked to send their badges again at `now`: a new round
    /// begins, its grace ending `REPLAY_GRACE` later. A round begun while
    /// another's grace runs replaces it.
    pub(crate) fn begin_replay(&mut self, now: u64) -> u64 {
        self.begin_round();
        self.grace_until = Some(now + REPLAY_GRACE);
        REPLAY_GRACE
    }

    /// A new round of asks begins, with no grace: the book goes out again so
    /// the bar knows what comes next is sent again.
    pub(crate) fn begin_round(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.mark(BadgeChange::default());
    }

    /// The round of asks the book is in.
    pub(crate) fn round(&self) -> u32 {
        self.epoch
    }

    /// The grace may have ended at `now`: every part not sent again in the
    /// round goes. Returns the time still left when it has not ended; the
    /// timer that asks can come early.
    pub(crate) fn end_replay(&mut self, now: u64) -> Option<u64> {
        let until = self.grace_until?;
        if now < until {
            return Some(until - now);
        }
        self.grace_until = None;
        let epoch = self.epoch;
        let (mut overlay_gone, mut progress_gone) = (false, false);
        for record in &mut self.records {
            if record.overlay.as_ref().is_some_and(|overlay| overlay.confirmed != epoch) {
                record.overlay = None;
                overlay_gone = true;
            }
            if record.progress.is_some_and(|progress| progress.confirmed != epoch) {
                record.progress = None;
                progress_gone = true;
            }
        }
        self.records.retain(|record| !record.is_empty());
        if overlay_gone || progress_gone {
            self.mark(BadgeChange { born: false, overlay: overlay_gone });
        }
        None
    }

    fn take_message(
        &mut self,
        message: BadgeMessage,
        owner_of: &dyn Fn(isize) -> Option<ProcessStamp>,
        copy_picture: &mut dyn FnMut(u32) -> Option<P>,
    ) -> Result<(), Refusal> {
        let window = message.window();
        let stamp = owner_of(window).ok_or(Refusal::BadgeWindow)?;
        let part = match message {
            BadgeMessage::Overlay { icon: 0, .. } => Part::Overlay(None),
            BadgeMessage::Overlay { icon, .. } => {
                let copy = copy_picture(icon);
                if copy.is_none() {
                    self.tally.note(Refusal::Overlay);
                }
                Part::Overlay(copy)
            }
            BadgeMessage::ProgressState { state, .. } => Part::State(state),
            BadgeMessage::ProgressValue { value, .. } => Part::Value(value),
        };
        let mut index = self.records.iter().position(|record| record.window == window);
        if let Some(held) = index.filter(|held| self.records[*held].process != stamp) {
            self.records.remove(held);
            self.mark(BadgeChange { born: false, overlay: true });
            index = None;
        }
        let index = match index {
            Some(index) => index,
            None if matches!(part, Part::Overlay(None) | Part::State(None)) => return Ok(()),
            None => self.admit(window, stamp, owner_of)?,
        };
        self.apply(index, part);
        Ok(())
    }

    /// Make room for a new record, or refuse it at the caps.
    fn admit(&mut self, window: isize, stamp: ProcessStamp, owner_of: &dyn Fn(isize) -> Option<ProcessStamp>) -> Result<usize, Refusal> {
        self.prune(owner_of);
        let of_process = self.records.iter().filter(|record| record.process == stamp).count();
        if of_process >= MOST_BADGES_PER_PROCESS || self.records.len() >= MOST_BADGES {
            return Err(Refusal::Flood);
        }
        self.records.push(BadgeRecord { window, process: stamp, overlay: None, progress: None });
        Ok(self.records.len() - 1)
    }

    fn apply(&mut self, index: usize, part: Part<P>) {
        let epoch = self.epoch;
        let next = self.sequence + 1;
        let Some(record) = self.records.get_mut(index) else {
            return;
        };
        let born = record.is_empty();
        let changed = match part {
            Part::Overlay(picture) => {
                let had = record.overlay.is_some();
                record.overlay = picture.map(|picture| Overlay { picture, sequence: next, confirmed: epoch });
                (had || record.overlay.is_some()).then_some(true)
            }
            Part::State(None) => record.progress.take().map(|_| false),
            Part::State(Some(state)) => {
                let value = record.progress.and_then(|progress| progress.value);
                set_progress(&mut record.progress, state, value, next, epoch)
            }
            Part::Value(value) => {
                let state = match record.progress.map(|progress| progress.state) {
                    None | Some(ProgressState::Indeterminate) => ProgressState::Normal,
                    Some(state) => state,
                };
                set_progress(&mut record.progress, state, Some(value), next, epoch)
            }
        };
        let empty = record.is_empty();
        if empty {
            self.records.remove(index);
        }
        if let Some(overlay) = changed {
            self.sequence = next;
            self.mark(BadgeChange { born: born && !empty, overlay });
        }
    }

    fn mark(&mut self, change: BadgeChange) {
        self.change = Some(self.change.map_or(change, |held| held.with(change)));
    }
}

/// Set `progress` to `state` and `value`, confirmed in `epoch`. Returns
/// `Some(false)` when the progress changed, `None` when only confirmed.
fn set_progress(progress: &mut Option<Progress>, state: ProgressState, value: Option<u16>, sequence: u64, epoch: u32) -> Option<bool> {
    if let Some(held) = progress.as_mut().filter(|held| held.state == state && held.value == value) {
        held.confirmed = epoch;
        return None;
    }
    *progress = Some(Progress { state, value, sequence, confirmed: epoch });
    Some(false)
}
