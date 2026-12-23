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
//! off the list. So the first change after its window is gone, with no owner
//! seen, is always taken for the same copy. A tool that copies without a window
//! just then is missed once, which is the lesser harm.

// -- Crate Imports --
use super::owner::{Origin, Owner};
use super::source::ClipboardSource;

/// A copy that was looked at, while its owner may still render it.
pub(super) struct LastCopy {
    /// Where it came from, as it was looked at.
    pub(super) origin: Origin,
    pub(super) left_out: bool,
    /// The last owner seen; `None` when it never had one.
    owner: Option<Owner>,
}

impl LastCopy {
    /// The copy just looked at, from `origin`.
    pub(super) fn now(clipboard: &dyn ClipboardSource, origin: Origin, left_out: bool) -> LastCopy {
        let owner = clipboard.owner().or_else(|| origin.owners.last().cloned());
        LastCopy { origin, left_out, owner }
    }

    /// Whether what the clipboard holds now is this copy, rendered, after a
    /// change that moved the sequence number by `moved` and came from
    /// `origin`. Another owner seen meanwhile made a new one, though it is
    /// gone by now.
    pub(super) fn is_still_there(&self, clipboard: &dyn ClipboardSource, origin: &Origin, moved: u32) -> bool {
        let is_ours = |seen: &Owner| self.owner.as_ref().is_some_and(|was| was.is_window_of(seen));
        if !origin.owners.iter().all(is_ours) {
            return false;
        }
        match (&self.owner, clipboard.owner()) {
            (Some(was), None) => !clipboard.window_lives(was),
            (_, Some(now)) => is_ours(&now) && moved <= clipboard.listed(),
            (None, None) => moved <= clipboard.listed(),
        }
    }
}
