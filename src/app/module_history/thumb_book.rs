//! The UI thread's book of history thumbnails: which keys are asked of the
//! worker and not answered (so a key is never asked twice at once), the
//! epoch the asks belong to, which keys the device holds, newest use last,
//! and which keys gave no picture. A new epoch (a filter, a new scale, the
//! view opened again) forgets every ask and every failure, so an answer
//! from before it is dropped when it comes, and a picture that would not
//! come is tried once more. The device keeps at most `RESIDENT_MOST`
//! thumbnails: keeping one more hands back the least recently used to
//! drop. A recording's facts read from its file are written once per run.

// -- Std Imports --
use std::collections::VecDeque;

// -- Crate Imports --
use crate::config::module_history::EntryId;

/// The most thumbnails the device keeps: a few screens of rows and cells.
pub(in crate::app) const RESIDENT_MOST: usize = 80;

/// What the UI thread knows of the thumbnails.
#[derive(Debug, Default)]
pub(in crate::app) struct ThumbBook {
    epoch: u64,
    in_flight: Vec<u64>,
    /// Keys on the device, the least recently used first.
    resident: VecDeque<u64>,
    /// Keys asked in the current round: what is on screen.
    current: Vec<u64>,
    /// Keys answered with no picture in this epoch: not asked again.
    failed: Vec<u64>,
    /// Entries whose recording facts were handed to the writer.
    facts_written: Vec<EntryId>,
}

impl ThumbBook {
    /// The epoch new asks belong to.
    pub(in crate::app) fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Start a new epoch: every ask under way is forgotten, and its answer
    /// will be dropped. Returns the new epoch.
    pub(in crate::app) fn new_epoch(&mut self) -> u64 {
        self.epoch += 1;
        self.in_flight.clear();
        self.failed.clear();
        self.epoch
    }

    /// The answer for `key` gave no picture: it is not asked again in this
    /// epoch.
    pub(in crate::app) fn fail(&mut self, key: u64) {
        if !self.failed.contains(&key) {
            self.failed.push(key);
        }
    }

    /// Whether entry `id`'s recording facts are to be written: only the
    /// first time they come.
    pub(in crate::app) fn first_facts(&mut self, id: &EntryId) -> bool {
        if self.facts_written.contains(id) {
            return false;
        }
        self.facts_written.push(id.clone());
        true
    }

    /// Whether `key` is to be asked of the worker now: not while it is asked
    /// already, nor while the device holds it (`on_device`), which counts as
    /// a use. A key the book thought resident but the device lost (a device
    /// recreated) is asked again.
    pub(in crate::app) fn ask(&mut self, key: u64, on_device: bool) -> bool {
        if !self.current.contains(&key) {
            self.current.push(key);
        }
        let resident = self.resident.iter().position(|kept| *kept == key);
        match (resident, on_device) {
            (Some(index), true) => {
                self.resident.remove(index);
                self.resident.push_back(key);
                return false;
            }
            (Some(index), false) => {
                self.resident.remove(index);
            }
            (None, _) => {}
        }
        if self.in_flight.contains(&key) || self.failed.contains(&key) {
            return false;
        }
        self.in_flight.push(key);
        true
    }

    /// Whether an answer for `key` asked in `epoch` is to be taken: one
    /// from an epoch since ended is dropped.
    pub(in crate::app) fn answered(&mut self, key: u64, epoch: u64) -> bool {
        if epoch != self.epoch {
            return false;
        }
        self.in_flight.retain(|asked| *asked != key);
        true
    }

    /// A new round of asks begins: the keys asked from now on are the ones
    /// on screen, which stay on the device.
    pub(in crate::app) fn begin_round(&mut self) {
        self.current.clear();
    }

    /// `key` is on the device now; the keys to drop to stay within the most
    /// the device keeps, least recently used first. That is `RESIDENT_MOST`,
    /// or twice the keys of the current round when a big window shows more;
    /// a key of the current round is never dropped.
    pub(in crate::app) fn keep(&mut self, key: u64) -> Vec<u64> {
        self.resident.retain(|kept| *kept != key);
        self.resident.push_back(key);
        let most = RESIDENT_MOST.max(self.current.len() * 2);
        let mut over = self.resident.len().saturating_sub(most);
        let mut dropped = Vec::new();
        let current = &self.current;
        self.resident.retain(|kept| {
            if over > 0 && !current.contains(kept) {
                over -= 1;
                dropped.push(*kept);
                return false;
            }
            true
        });
        dropped
    }

    /// Forget everything as the views close: the keys to drop from the
    /// device, and a new epoch so nothing still under way is taken.
    pub(in crate::app) fn close(&mut self) -> Vec<u64> {
        self.new_epoch();
        self.current.clear();
        self.resident.drain(..).collect()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RESIDENT_MOST, ThumbBook};
    use crate::config::module_history::EntryId;

    #[test]
    fn a_picture_that_would_not_come_is_not_asked_again_until_a_new_epoch() {
        let mut book = ThumbBook::default();
        assert!(book.ask(5, false));
        assert!(book.answered(5, book.epoch()));
        book.fail(5);
        assert!(!book.ask(5, false), "failed in this epoch: the placeholder stays, nothing is asked");
        book.new_epoch();
        assert!(book.ask(5, false), "a new epoch tries it once more");
    }

    #[test]
    fn a_recording_s_facts_are_written_once() {
        let mut book = ThumbBook::default();
        let id = EntryId::from_parts(1_794_560_400, 7, 1).expect("in range");
        assert!(book.first_facts(&id));
        assert!(!book.first_facts(&id), "a second answer for another size writes nothing");
        book.new_epoch();
        assert!(!book.first_facts(&id), "nor after a new epoch");
    }

    #[test]
    fn a_key_is_asked_once_until_answered_and_not_while_on_the_device() {
        let mut book = ThumbBook::default();
        assert!(book.ask(7, false));
        assert!(!book.ask(7, false), "under way: not asked twice");
        assert!(book.answered(7, book.epoch()));
        assert!(book.keep(7).is_empty());
        assert!(!book.ask(7, true), "on the device: drawn, not asked");
        assert!(book.ask(7, false), "the device lost it: asked again");
    }

    #[test]
    fn an_answer_from_an_ended_epoch_is_dropped_and_its_key_asked_afresh() {
        let mut book = ThumbBook::default();
        let first = book.epoch();
        assert!(book.ask(1, false) && book.ask(2, false));
        let second = book.new_epoch();
        assert_ne!(first, second);
        assert!(!book.answered(1, first), "late: dropped");
        assert!(book.ask(2, false), "forgotten with its epoch: asked again under the new one");
        assert!(!book.ask(2, false));
        assert!(book.answered(2, second));
        assert!(!book.answered(2, first), "a second late answer is dropped too");
    }

    #[test]
    fn a_big_window_keeps_every_key_it_asked_for_and_a_small_one_keeps_80() {
        let mut book = ThumbBook::default();
        book.begin_round();
        for key in 0..300 {
            book.ask(key, false);
        }
        for key in 0..300 {
            assert!(book.keep(key).is_empty(), "key {key} of the ask stays");
        }
        book.begin_round();
        book.ask(1000, false);
        let dropped = book.keep(1000);
        assert_eq!(dropped.len(), 300 + 1 - RESIDENT_MOST, "a new round of one key is held to 80 again");
        assert!(!dropped.contains(&1000));
    }

    #[test]
    fn the_device_keeps_the_most_recently_used_and_hands_back_the_rest() {
        let mut book = ThumbBook::default();
        let total = RESIDENT_MOST as u64;
        for key in 0..total {
            assert!(book.keep(key).is_empty());
        }
        assert!(!book.ask(0, true), "a use moves key 0 to the newest end");
        assert_eq!(book.keep(total), [1], "the least recently used goes");
        assert_eq!(book.keep(total + 1), [2]);
        assert!(book.keep(total + 1).is_empty(), "kept again: nothing more goes");
        let mut dropped = book.close();
        dropped.sort_unstable();
        assert_eq!(dropped.len(), RESIDENT_MOST);
        assert!(dropped.contains(&0) && !dropped.contains(&1));
        assert!(book.close().is_empty());
    }
}
