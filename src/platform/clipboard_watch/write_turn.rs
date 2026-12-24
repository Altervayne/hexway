//! The watch's turn to write: the item asked for goes on the clipboard once
//! the copy it takes the place of was looked at. A copy made after the pick
//! stays, and the item is refused.

// -- Crate Imports --
use super::WriteAnswer;
use super::watch_loop::Watcher;
use super::write::{NotDone, ready_write, write};
use crate::platform::SystemEvent;

/// The sequence numbers the clipboard went through with nothing newly copied:
/// reading a format rendered late moves the number, and so does the watch's
/// own write. A pick made at any of them was made over what is there now.
#[derive(Clone, Copy)]
pub(super) struct SameCopy {
    first: u32,
    last: u32,
}

impl SameCopy {
    pub(super) fn numbered(sequence: u32) -> SameCopy {
        SameCopy { first: sequence, last: sequence }
    }

    /// The number moved to `sequence` without a new copy.
    pub(super) fn go_to(&mut self, sequence: u32) {
        self.last = sequence;
    }

    /// The number now of what was there at `since`, unless something was
    /// copied after it.
    fn number_since(self, since: u32) -> u32 {
        let known = since.wrapping_sub(self.first) <= self.last.wrapping_sub(self.first);
        if known { self.last } else { since }
    }
}

impl Watcher<'_> {
    /// Write the item that waits, if one does, and leave the answer. Returns
    /// whether a copy is to be looked at now: the one the item waits for, or
    /// one whose message a pause between two tries has taken.
    pub(super) fn write_waiting(&mut self) -> bool {
        let (serial, item, ready) = match (self.shared.take_write(), self.write.take()) {
            (Some(order), _) => (order.serial, order.item, ready_write(self.writer, order)),
            (None, Some(ready)) => (ready.serial, ready.item, Ok(ready)),
            (None, None) => return false,
        };
        let pause = |time| self.changes.wait(Some(time));
        let written = ready.map_err(NotDone::Failed).and_then(|ready| {
            let numbers = (self.seen, self.same.number_since(ready.since));
            write((self.clipboard, self.writer), ready, numbers, &|| self.shared.stopping(), pause)
        });
        let result = match written {
            Ok(()) => Ok(self.pass_own_write()),
            Err(NotDone::Failed(failure)) => Err(failure),
            Err(NotDone::Newer(ready)) => {
                self.write = Some(ready);
                return true;
            }
        };
        if let Ok(mut answers) = self.shared.written.lock() {
            answers.push(WriteAnswer { serial, item, result });
        }
        (self.wake)(SystemEvent::ClipboardWritten);
        !self.is_up_to_date()
    }

    /// The clipboard, closed again, is as this thread wrote it: nothing to look
    /// at. Returns its number, or 0 when a copy made since has taken the item's
    /// name off it; that one is looked at.
    fn pass_own_write(&mut self) -> u32 {
        let sequence = self.clipboard.sequence();
        if !self.writer.names_item() {
            return 0;
        }
        self.seen = sequence;
        self.last = None;
        self.same.go_to(sequence);
        sequence
    }
}
