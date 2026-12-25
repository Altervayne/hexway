//! One look of the watch at the clipboard: which copy a change is, before
//! anything of it is judged. The clipboard is closed here, so it can change
//! between any two of these calls; a look that met such a change starts over.

// -- Std Imports --
use std::cell::OnceCell;
use std::sync::atomic::Ordering;

// -- Crate Imports --
use super::last_copy::{Change, LastCopy, Seen};
use super::markers::kept_out;
use super::owner::{Origin, Owner};
use super::rules::ReadSet;
use super::source::{ClipboardSource, Marker};
use super::watch_loop::{Look, MOST_CHANGES, Watcher};
use super::write_turn::SameCopy;

/// How many times one look asks a window for an answer before it counts as
/// closing. A busy PC can keep a window that lives from answering the first.
pub(super) const MOST_PINGS: usize = 8;

/// The number of what the clipboard holds and where it comes from. A copy
/// rendered as it is asked after is asked after again, so both are of one
/// moment.
pub(super) fn held_at_start(clipboard: &dyn ClipboardSource) -> (u32, Origin) {
    let mut sequence = clipboard.sequence();
    let mut tries = 0;
    loop {
        let mut origin = Origin::default();
        origin.note(clipboard);
        let now = clipboard.sequence();
        tries += 1;
        if now == sequence || tries == MOST_CHANGES {
            return (now, origin);
        }
        sequence = now;
    }
}

impl Watcher<'_> {
    /// Look at what the clipboard holds when it changed since the last look.
    /// Who owns it is noted in `origin`, and what was seen of the last copy
    /// joins that when this is still it.
    pub(super) fn look(&mut self, origin: &mut Origin) -> Look {
        let (shared, clipboard) = (self.shared, self.clipboard);
        let sequence = clipboard.sequence();
        if [0, self.seen].contains(&sequence) {
            return Look::Nothing;
        }
        // After the number was read: a copy made once this is noted has
        // another number, and is looked at anew.
        origin.note(clipboard);
        let cleared = shared.cleared.swap(false, Ordering::SeqCst);
        if let Some(last) = &mut self.last {
            last.left_out |= cleared;
        }
        let (moved, listed) = (sequence.wrapping_sub(self.seen), clipboard.listed());
        let goes_on = || clipboard.sequence() == sequence && !shared.stopping();
        // Asked of one window at most: the owner now is the last copy's, or
        // the last copy's was not asked.
        let answer = OnceCell::new();
        let ask = |owner: &Owner| (0..MOST_PINGS).any(|_| goes_on() && clipboard.window_answers(owner));
        let is_open = |owner: &Owner| *answer.get_or_init(|| ask(owner));
        let change = |last: &LastCopy| last.change(origin, (moved, listed), &is_open);
        let change = self.last.as_ref().map_or(Change::New, change);
        let (kept_out, marked) = (kept_out(clipboard), clipboard.carries(Marker::HistoryAllowed));
        let made_after = self.made_after(origin, (moved, listed), &is_open);
        if shared.stopping() {
            return Look::Stopped;
        }
        // All of that was read of one copy, or tells nothing.
        if !goes_on() {
            return Look::Newer;
        }
        let before = (self.seen, self.same);
        (self.seen, self.made_after) = (sequence, made_after);
        match change {
            Change::Rendered => self.same.go_to(sequence),
            Change::Unknown | Change::New => self.same = SameCopy::numbered(sequence),
        }
        if change == Change::Rendered && self.last.as_ref().is_some_and(|last| last.left_out) {
            self.note_closing();
            return Look::Nothing;
        }
        // `origin` is of this change alone until the look ends: one that starts
        // over compares it with the last copy again.
        let mut whole = origin.clone();
        let carried = self.last.as_ref().and_then(|last| last.carried(change));
        self.kinds = carried.map_or(ReadSet::EVERYTHING, |seen| seen.kinds);
        if let Some(seen) = carried {
            whole.join(&seen.origin);
        }
        let own = || {
            let kinds = shared.allowed(made_after, origin);
            (Seen { origin: origin.clone(), kinds: kinds.unwrap_or(ReadSet::TEXT_ONLY) }, kinds.is_some())
        };
        if change == Change::Unknown {
            let (seen, allowed) = own();
            let allowed = allowed && !kept_out;
            let left_out = self.last.as_ref().is_some_and(|last| last.leaves_out(marked));
            if left_out || allowed && self.allowed(&whole).is_none() {
                let mut last = LastCopy::after(self.last.as_ref(), change, seen, true);
                // Were it a new copy, the rules may leave that one out too, and
                // its own closing would be still to come.
                (last.is_doubted, last.is_marked) = (allowed, marked);
                if allowed {
                    eprintln!("hexway: a clipboard change is not recorded: it may be an earlier copy that was left out");
                }
                self.last = Some(last);
                self.note_closing();
                return Look::Nothing;
            }
        }
        let look = self.judge_and_read(sequence, &whole);
        if let Look::Newer = look {
            // The next look measures the whole change from the same place.
            (self.seen, self.same) = before;
        } else {
            self.last = Some(LastCopy::after(self.last.as_ref(), change, own().0, matches!(look, Look::LeftOut)));
            self.note_closing();
            *origin = whole;
        }
        look
    }

    /// The number after which the copy looked at was made, for the rules that
    /// were in force meanwhile. That is the last look's, unless the copy is
    /// known to be younger: each format it lists moved the number by one.
    fn made_after(&self, origin: &Origin, (moved, listed): (u32, u32), is_open: &dyn Fn(&Owner) -> bool) -> u32 {
        if moved <= listed || !self.shared.has_replaced_since(self.seen) {
            return self.seen;
        }
        // A program that closes empties the clipboard too, over an older copy.
        let is_new = self.clipboard.owner().is_some() && origin.owners.last().is_some_and(is_open);
        if is_new { self.seen.wrapping_add(moved - listed - 1) } else { self.seen }
    }

    /// What may be read of the copy looked at, from `origin`: what the rules
    /// allow, but no kind that was kept out as it was copied.
    pub(super) fn allowed(&self, origin: &Origin) -> Option<ReadSet> {
        Some(self.shared.allowed(self.made_after, origin)?.and(self.kinds))
    }

    /// Keep the last copy to the kinds the rules allow by now.
    pub(super) fn narrow_last(&mut self) {
        let (shared, made_after) = (self.shared, self.made_after);
        for seen in self.last.iter_mut().flat_map(|last| [&mut last.whole, &mut last.own]) {
            seen.kinds = seen.kinds.and(shared.allowed(made_after, &seen.origin).unwrap_or(ReadSet::TEXT_ONLY));
        }
    }

    /// Note when the last copy's program has nothing left to do as it closes:
    /// nobody owns the clipboard, and all its owner did as it went was seen.
    pub(super) fn note_closing(&mut self) {
        let is_past = self.clipboard.owner().is_none() && self.clipboard.sequence() == self.seen;
        if let Some(last) = &mut self.last {
            last.is_past_closing |= is_past;
        }
    }
}
