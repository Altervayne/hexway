//! The latest-frame slot between the player's thread and the UI thread.
//! The player puts each frame it shows; the UI takes the newest when it
//! comes to draw, and a frame it never took is replaced, never queued, so a
//! slow UI skips frames instead of falling behind. Putting into an empty
//! slot asks for one signal; putting over a frame not yet taken asks for
//! none, since the signal for that one is still on its way.

// -- Std Imports --
use std::sync::{Mutex, PoisonError};

/// One frame at most, the newest.
pub(in crate::app) struct FrameSlot<Frame> {
    held: Mutex<Option<Frame>>,
}

impl<Frame> Default for FrameSlot<Frame> {
    fn default() -> Self {
        FrameSlot { held: Mutex::new(None) }
    }
}

impl<Frame> FrameSlot<Frame> {
    /// Put `frame` in, replacing one not yet taken. Returns whether the slot
    /// was empty: the taker then needs a signal.
    pub(in crate::app) fn put(&self, frame: Frame) -> bool {
        self.held.lock().unwrap_or_else(PoisonError::into_inner).replace(frame).is_none()
    }

    /// Take the newest frame, leaving the slot empty.
    pub(in crate::app) fn take(&self) -> Option<Frame> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::FrameSlot;

    #[test]
    fn the_slot_keeps_only_the_newest_frame() {
        let slot = FrameSlot::default();
        assert!(slot.put(1), "an empty slot asks for a signal");
        assert!(!slot.put(2), "a frame not yet taken: its signal is on its way");
        assert!(!slot.put(3));
        assert_eq!(slot.take(), Some(3), "the newest, never a queue");
        assert_eq!(slot.take(), None, "taking empties it");
        assert!(slot.put(4), "empty again, so a new signal");
        assert_eq!(slot.take(), Some(4));
    }
}
