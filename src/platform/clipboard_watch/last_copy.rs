//! The last copy looked at, remembered so it is judged once. A program that
//! renders its copy late changes the clipboard again long after the copy:
//! for good as it closes, by which time another program is in front and
//! nobody owns the clipboard. Such a change is the same copy: one left out
//! stays left out whatever the rules say by then, and one that was read is
//! judged by where it came from too.
//!
//! Windows' sequence number tells it from a new copy of the same window. A
//! new copy moves it by one as the clipboard is emptied and by one for each
//! format then listed, the ones Windows derives included; rendering moves it
//! by one at most for each format promised, all of them listed. A closing
//! program can look like a new copy all the same: some empty the clipboard
//! before their last rendering, and Windows takes the formats nobody rendered
//! off the list. Windows also takes the clipboard from a closing window some
//! time before the window itself is gone. So a change too large for rendering
//! is a new copy only once that window answers a message, which a closing one
//! does not. Without an answer the change counts as the same copy, once. After
//! a copy left out it stays out: a copy by a tool without a window, or by a
//! program too busy to answer, can be missed then, which is the lesser harm.

// -- Crate Imports --
use super::owner::{Origin, Owner};
use super::rules::ReadSet;

/// What a change of the clipboard is to the last copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    /// The same copy, rendered.
    Rendered,
    /// The same copy as its program closes, or a new one.
    Unknown,
    New,
}

/// Where a copy comes from, and the kinds it may be read for: one kept out as
/// it was copied stays out though it is kept by the time it is rendered.
#[derive(Clone)]
pub(super) struct Seen {
    pub(super) origin: Origin,
    pub(super) kinds: ReadSet,
}

impl Seen {
    fn joined(mut self, older: &Seen) -> Seen {
        self.origin.join(&older.origin);
        self.kinds = self.kinds.and(older.kinds);
        self
    }
}

/// A copy that was looked at, while its owner may still render it.
pub(super) struct LastCopy {
    /// What was seen of it, and of the copy before when it may be that one:
    /// what a rendering of it is judged by.
    pub(super) whole: Seen,
    /// What was seen of it alone: what a change that may be its closing is
    /// judged by. The copy before cannot come back a second time, so nothing
    /// of that one is kept for longer.
    pub(super) own: Seen,
    pub(super) left_out: bool,
    /// Left out only because it may be the copy before: the next change that
    /// may be this one is read.
    pub(super) is_doubted: bool,
    /// Left out in doubt with a marker nobody read, which may have been a no.
    pub(super) is_marked: bool,
    /// Its program has no closing left to do: a change too large for rendering
    /// is a new copy.
    pub(super) is_past_closing: bool,
}

impl LastCopy {
    pub(super) fn new(own: Seen, left_out: bool) -> LastCopy {
        let whole = own.clone();
        LastCopy { whole, own, left_out, is_doubted: false, is_marked: false, is_past_closing: false }
    }

    /// The copy of which `own` was seen, which `change` made of `last`.
    pub(super) fn after(last: Option<&LastCopy>, change: Change, own: Seen, left_out: bool) -> LastCopy {
        let mut next = LastCopy::new(own, left_out);
        if let Some((last, carried)) = last.and_then(|last| Some((last, last.carried(change)?))) {
            next.whole = next.whole.joined(carried);
            next.own = match change {
                Change::Rendered => next.own.joined(&last.own),
                // A window without its clipboard is seen no more; it is still
                // the one that closes.
                _ => Seen { origin: next.own.origin.with_window_of(&last.own.origin), ..next.own },
            };
        }
        next
    }

    /// What of this copy still counts for the one `change` made of it.
    pub(super) fn carried(&self, change: Change) -> Option<&Seen> {
        match change {
            Change::Rendered => Some(&self.whole),
            Change::Unknown => Some(&self.own),
            Change::New => None,
        }
    }

    /// Whether a change that may be this copy is left out for that alone.
    /// `marked` is whether it has a marker of its own to be judged by.
    pub(super) fn leaves_out(&self, marked: bool) -> bool {
        self.left_out && !(self.is_doubted && (marked || !self.is_marked))
    }

    /// What a change is that moved the sequence number by `moved`, left
    /// `listed` formats and came from `origin`. Another owner seen meanwhile
    /// made a new copy, though it is gone by now. `is_open` is whether a
    /// window is there and not closing.
    pub(super) fn change(
        &self,
        origin: &Origin,
        (moved, listed): (u32, u32),
        is_open: &dyn Fn(&Owner) -> bool,
    ) -> Change {
        let owner = self.whole.origin.owners.last();
        let is_ours = |seen: &Owner| owner.is_some_and(|was| was.is_window_of(seen));
        if !origin.owners.iter().all(is_ours) {
            return Change::New;
        }
        if moved <= listed {
            return Change::Rendered;
        }
        let Some(was) = owner.filter(|_| !self.is_past_closing) else {
            return Change::New;
        };
        if is_open(was) { Change::New } else { Change::Unknown }
    }
}
