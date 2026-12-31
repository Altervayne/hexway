//! What a hook heard, on its way to the UI thread: a small ring of atomics
//! with one writer, the hook's thread, and one reader, the UI thread. Nothing
//! is allocated or waited for on the writer's side. The queue also knows when
//! the UI has stalled, from how long its oldest entry has waited.

// -- Std Imports --
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

// -- Crate Imports --
use super::{RingHeard, RingInput, RingKey};
use crate::platform::input::PhysicalPoint;

/// The most entries that wait at once.
const CAPACITY: usize = 32;
/// The room kept free, so a release is still said after the last key.
const SPARE: usize = 4;
/// An entry that waited this long says the UI has stalled.
const STALL: u64 = 1000;
/// The bits of an entry's word above its time.
const TIME_BITS: u32 = 48;

/// One entry: its kind and time in one word, its position in the other.
#[derive(Default)]
struct Entry {
    word: AtomicU64,
    place: AtomicU64,
}

/// The entries heard and not yet taken, oldest first.
#[derive(Default)]
pub(super) struct HeardQueue {
    entries: [Entry; CAPACITY],
    /// How many were ever written, and ever taken: both wrap.
    written: AtomicUsize,
    taken: AtomicUsize,
}

impl HeardQueue {
    /// Note `input`, heard at `now` milliseconds. Only the hook's thread
    /// calls this. Returns whether there was room.
    pub(super) fn note(&self, now: u64, input: RingInput) -> bool {
        let written = self.written.load(Ordering::Relaxed);
        if written.wrapping_sub(self.taken.load(Ordering::Acquire)) >= CAPACITY {
            return false;
        }
        let entry = &self.entries[written % CAPACITY];
        let (kind, place) = pack(input);
        entry.word.store(u64::from(kind) << TIME_BITS | now & ((1 << TIME_BITS) - 1), Ordering::Relaxed);
        entry.place.store(place, Ordering::Relaxed);
        self.written.store(written.wrapping_add(1), Ordering::Release);
        true
    }

    /// Whether the UI has stalled at `now`: its oldest entry has waited for
    /// `STALL`, or the queue is nearly full. Only the hook's thread asks.
    pub(super) fn stalled(&self, now: u64) -> bool {
        let taken = self.taken.load(Ordering::Acquire);
        let waiting = self.written.load(Ordering::Relaxed).wrapping_sub(taken);
        if waiting == 0 {
            return false;
        }
        // The entry stays whole even if it is taken meanwhile: only this
        // thread writes one.
        let (_, at) = parts(self.entries[taken % CAPACITY].word.load(Ordering::Relaxed));
        waiting >= CAPACITY - SPARE || now.saturating_sub(at) >= STALL
    }

    /// Everything heard since the last take, oldest first. Only the UI
    /// thread calls this.
    pub(super) fn take(&self) -> Vec<RingHeard> {
        let (written, mut taken) = (self.written.load(Ordering::Acquire), self.taken.load(Ordering::Relaxed));
        let mut heard = Vec::with_capacity(written.wrapping_sub(taken));
        while taken != written {
            let entry = &self.entries[taken % CAPACITY];
            let (kind, at) = parts(entry.word.load(Ordering::Relaxed));
            if let Some(input) = unpack(kind, entry.place.load(Ordering::Relaxed)) {
                heard.push(RingHeard { at: Duration::from_millis(at), input });
            }
            taken = taken.wrapping_add(1);
        }
        self.taken.store(taken, Ordering::Release);
        heard
    }
}

/// An entry's kind and time.
fn parts(word: u64) -> (u8, u64) {
    ((word >> TIME_BITS) as u8, word & ((1 << TIME_BITS) - 1))
}

fn pack(input: RingInput) -> (u8, u64) {
    let place = |point: PhysicalPoint| u64::from(point.x as u32) << 32 | u64::from(point.y as u32);
    match input {
        RingInput::ShortcutReleased(None) => (0, 0),
        RingInput::OtherKey => (1, 0),
        RingInput::ButtonDown(point) => (2, place(point)),
        RingInput::ButtonUp(point) => (3, place(point)),
        RingInput::Unheard => (4, 0),
        RingInput::Key(RingKey::Left) => (5, 0),
        RingInput::Key(RingKey::Right) => (6, 0),
        RingInput::Key(RingKey::Up) => (7, 0),
        RingInput::Key(RingKey::Down) => (8, 0),
        RingInput::Key(RingKey::Enter) => (9, 0),
        RingInput::Key(RingKey::Escape) => (10, 0),
        RingInput::Key(RingKey::Backspace) => (11, 0),
        RingInput::Key(RingKey::Digit(number)) => (12, u64::from(number)),
        RingInput::ShortcutReleased(Some(point)) => (13, place(point)),
        RingInput::ShortcutWasUp => (14, 0),
        RingInput::ButtonUnheard => (15, 0),
        RingInput::ClickDown(point) => (16, place(point)),
    }
}

/// The exact inverse of `pack`.
fn unpack(kind: u8, place: u64) -> Option<RingInput> {
    let point = PhysicalPoint { x: (place >> 32) as u32 as i32, y: place as u32 as i32 };
    Some(match kind {
        0 => RingInput::ShortcutReleased(None),
        1 => RingInput::OtherKey,
        2 => RingInput::ButtonDown(point),
        3 => RingInput::ButtonUp(point),
        4 => RingInput::Unheard,
        5 => RingInput::Key(RingKey::Left),
        6 => RingInput::Key(RingKey::Right),
        7 => RingInput::Key(RingKey::Up),
        8 => RingInput::Key(RingKey::Down),
        9 => RingInput::Key(RingKey::Enter),
        10 => RingInput::Key(RingKey::Escape),
        11 => RingInput::Key(RingKey::Backspace),
        12 => RingInput::Key(RingKey::Digit(place as u8)),
        13 => RingInput::ShortcutReleased(Some(point)),
        14 => RingInput::ShortcutWasUp,
        15 => RingInput::ButtonUnheard,
        16 => RingInput::ClickDown(point),
        _ => return None,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CAPACITY, HeardQueue, SPARE};
    use crate::platform::input::PhysicalPoint;
    use crate::platform::ring_input::{RingInput, RingKey};
    use std::sync::Arc;
    use std::time::Duration;

    fn every_input() -> Vec<RingInput> {
        use RingKey::*;
        let point = PhysicalPoint { x: -1920, y: 1079 };
        [Left, Right, Up, Down, Enter, Escape, Backspace, Digit(1), Digit(8)]
            .map(RingInput::Key)
            .into_iter()
            .chain([RingInput::ShortcutReleased(None), RingInput::ShortcutReleased(Some(point)), RingInput::ShortcutWasUp])
            .chain([RingInput::OtherKey, RingInput::Unheard, RingInput::ButtonUnheard])
            .chain([RingInput::ButtonDown(point), RingInput::ButtonUp(PhysicalPoint { x: 4000, y: -7 })])
            .chain([RingInput::ClickDown(point)])
            .collect()
    }

    #[test]
    fn every_input_comes_out_as_it_went_in_with_its_time_oldest_first_and_once() {
        let queue = HeardQueue::default();
        for (place, input) in every_input().into_iter().enumerate() {
            assert!(queue.note(5_000_000_000 + place as u64, input));
        }
        let taken = queue.take();
        assert_eq!(taken.iter().map(|heard| heard.input).collect::<Vec<_>>(), every_input());
        assert_eq!(taken[1].at, Duration::from_millis(5_000_000_001));
        assert!(queue.take().is_empty());
    }

    #[test]
    fn the_ui_has_stalled_once_the_oldest_entry_waited_a_second_and_is_back_after_a_take() {
        let queue = HeardQueue::default();
        assert!(!queue.stalled(9_999), "nothing waits");
        queue.note(1_000, RingInput::OtherKey);
        queue.note(1_900, RingInput::OtherKey);
        assert!(!queue.stalled(1_999));
        assert!(queue.stalled(2_000), "judged by the oldest");
        queue.take();
        assert!(!queue.stalled(9_999));
    }

    #[test]
    fn a_nearly_full_queue_counts_as_a_stall_and_a_full_one_refuses() {
        let queue = HeardQueue::default();
        for count in 0..CAPACITY {
            assert_eq!(queue.stalled(0), count >= CAPACITY - SPARE, "{count}");
            assert!(queue.note(0, RingInput::OtherKey));
        }
        assert!(!queue.note(0, RingInput::ShortcutReleased(None)));
        assert_eq!(queue.take().len(), CAPACITY);
        assert!(queue.note(0, RingInput::ShortcutReleased(None)));
    }

    #[test]
    fn a_reader_on_another_thread_takes_every_entry_once_and_in_order() {
        const ENTRIES: u64 = 20_000;
        let queue = Arc::new(HeardQueue::default());
        let writer = Arc::clone(&queue);
        let writing = std::thread::spawn(move || {
            for time in 0..ENTRIES {
                let input = RingInput::ButtonDown(PhysicalPoint { x: time as i32, y: -(time as i32) });
                while !writer.note(time, input) {
                    std::thread::yield_now();
                }
            }
        });
        let mut next = 0;
        while next < ENTRIES {
            for heard in queue.take() {
                assert_eq!(heard.at, Duration::from_millis(next));
                assert_eq!(heard.input, RingInput::ButtonDown(PhysicalPoint { x: next as i32, y: -(next as i32) }));
                next += 1;
            }
            std::thread::yield_now();
        }
        writing.join().expect("the writer");
    }
}
