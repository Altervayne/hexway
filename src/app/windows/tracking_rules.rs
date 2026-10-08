//! The window tracking's rules, apart from any window: how a batch of changes
//! repaints the lists (a title alone waits for a trailing timer, so a window
//! rewriting its title many times a second costs a few frames, not one each),
//! and how often a Store frame whose app is not known yet is asked again.

// -- Std Imports --
use std::time::Duration;

/// The first and second retry of a Store frame's facts; there is no third.
const RETRY_WAITS: [Duration; 2] = [Duration::from_millis(500), Duration::from_secs(2)];

/// How a batch of changes repaints the lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Repaint {
    Now,
    /// Only titles changed: repaint when the trailing wait ends.
    Trailing,
    Nothing,
}

/// What a batch of changes did to the lists so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct ListChanges {
    changed: bool,
    retitled: bool,
}

impl ListChanges {
    /// A window was read again: `title_only` when its title alone changed,
    /// `shown_changed` when what its button shows did.
    pub(in crate::app) fn read(&mut self, title_only: bool, shown_changed: bool) {
        if title_only {
            self.retitled = true;
        } else {
            self.changed |= shown_changed;
        }
    }

    /// Something other than a reading changed what the lists show, when
    /// `changed`.
    pub(in crate::app) fn note(&mut self, changed: bool) {
        self.changed |= changed;
    }

    pub(in crate::app) fn repaint(self) -> Repaint {
        if self.changed {
            Repaint::Now
        } else if self.retitled {
            Repaint::Trailing
        } else {
            Repaint::Nothing
        }
    }
}

/// How long the retry `attempt` (from one) of a Store frame's facts waits, or
/// `None` once the retries are spent.
pub(in crate::app) fn retry_wait(attempt: u8) -> Option<Duration> {
    let index = usize::from(attempt).checked_sub(1)?;
    RETRY_WAITS.get(index).copied()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ListChanges, Repaint, retry_wait};
    use std::time::Duration;

    #[test]
    fn a_title_alone_waits_and_anything_else_repaints_at_once() {
        let mut titles = ListChanges::default();
        titles.read(true, true);
        assert_eq!(titles.repaint(), Repaint::Trailing);
        titles.read(false, true);
        assert_eq!(titles.repaint(), Repaint::Now);
        let mut quiet = ListChanges::default();
        quiet.read(false, false);
        quiet.note(false);
        assert_eq!(quiet.repaint(), Repaint::Nothing);
        quiet.note(true);
        assert_eq!(quiet.repaint(), Repaint::Now);
    }

    #[test]
    fn a_store_frame_is_asked_again_twice_and_no_more() {
        assert_eq!(retry_wait(0), None);
        assert_eq!(retry_wait(1), Some(Duration::from_millis(500)));
        assert_eq!(retry_wait(2), Some(Duration::from_secs(2)));
        assert_eq!(retry_wait(3), None);
    }
}
