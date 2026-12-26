//! The captures waiting for the UI thread, each with where it comes from, so
//! rules changed meanwhile still apply to it. The newest always fits: past
//! either bound the oldest go. Those, and the copies that could not be read,
//! are counted.

// -- Std Imports --
use std::collections::VecDeque;

// -- Crate Imports --
use super::owner::Origin;
use super::read::{Capture, MOST_CAPTURE_BYTES};
use super::rules::{WatchRules, decide};

const MOST_CAPTURES: usize = 32;
const MOST_WAITING_BYTES: usize = MOST_CAPTURE_BYTES;

/// What the UI thread takes at once.
#[derive(Debug, Default)]
pub struct Captures {
    /// Oldest first.
    pub captures: Vec<Capture>,
    /// How many copies the rules allow were lost since the last take: too many
    /// waited, another program kept the clipboard, or theirs did not answer.
    pub dropped: u64,
    /// The sequence number of the last copy its own program asked to keep out,
    /// when one came since the last take.
    pub withheld: Option<u32>,
}

#[derive(Default)]
pub(super) struct CaptureQueue {
    waiting: VecDeque<(Capture, Origin)>,
    bytes: usize,
    dropped: u64,
    withheld: Option<u32>,
}

impl CaptureQueue {
    pub(super) fn push(&mut self, capture: Capture, origin: Origin) {
        self.push_within(capture, origin, MOST_CAPTURES, MOST_WAITING_BYTES);
    }

    fn push_within(&mut self, capture: Capture, origin: Origin, most_captures: usize, most_bytes: usize) {
        let size = capture.size();
        while self.waiting.len() >= most_captures || self.bytes + size > most_bytes {
            let Some((oldest, _)) = self.waiting.pop_front() else {
                break;
            };
            self.bytes -= oldest.size();
            self.dropped += 1;
        }
        self.bytes += size;
        self.waiting.push_back((capture, origin));
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    /// Count a copy that could not be read.
    pub(super) fn lose(&mut self) {
        self.dropped += 1;
    }

    /// Note that the copy numbered `sequence` was kept out by its own program.
    pub(super) fn withhold(&mut self, sequence: u32) {
        self.withheld = Some(sequence);
    }

    /// Remove what `rules` leave out, counted nowhere. Returns whether
    /// anything went.
    pub(super) fn keep_within(&mut self, rules: &WatchRules) -> bool {
        let formats = |capture: &Capture| capture.formats.len() + capture.too_large.len();
        let count = |waiting: &VecDeque<(Capture, Origin)>| waiting.iter().map(|(capture, _)| 1 + formats(capture)).sum::<usize>();
        let before = count(&self.waiting);
        let waiting = std::mem::take(&mut self.waiting);
        self.waiting = waiting
            .into_iter()
            .filter_map(|(capture, origin)| Some((capture.within(decide(rules, false, &origin)?)?, origin)))
            .collect();
        self.bytes = self.waiting.iter().map(|(capture, _)| capture.size()).sum();
        count(&self.waiting) < before
    }

    pub(super) fn take(&mut self) -> Captures {
        let CaptureQueue { waiting, dropped, withheld, .. } = std::mem::take(self);
        Captures { captures: waiting.into_iter().map(|(capture, origin)| Capture { origin, ..capture }).collect(), dropped, withheld }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CaptureQueue, MOST_CAPTURES, Origin, WatchRules};
    use crate::platform::clipboard_watch::owner::Owner;
    use crate::platform::clipboard_watch::read::{Capture, CapturedFormat};
    use crate::platform::clipboard_watch::source::ClipboardFormat::{self, Dib, Html, Text};

    fn capture(first: u8, size: usize) -> Capture {
        let bytes = vec![first; size];
        Capture { formats: vec![CapturedFormat { format: Text, bytes }], ..Capture::default() }
    }

    fn firsts(queue: &mut CaptureQueue) -> (Vec<u8>, u64) {
        let taken = queue.take();
        (taken.captures.iter().map(|capture| capture.formats[0].bytes[0]).collect(), taken.dropped)
    }

    #[test]
    fn a_full_queue_drops_its_oldest_and_counts_them_until_taken() {
        let mut queue = CaptureQueue::default();
        for number in 0..MOST_CAPTURES as u8 + 3 {
            queue.push(capture(number, 1), Origin::default());
        }
        let (kept, dropped) = firsts(&mut queue);
        assert_eq!((kept.len(), kept[0], dropped), (MOST_CAPTURES, 3, 3));
        assert_eq!(firsts(&mut queue), (vec![], 0));
        queue.push(capture(9, 1), Origin::default());
        assert_eq!(firsts(&mut queue), (vec![9], 0));
    }

    #[test]
    fn waiting_bytes_are_bounded_and_the_newest_always_fits() {
        let mut queue = CaptureQueue::default();
        for (number, size) in [(1, 4), (2, 4), (3, 4)] {
            queue.push_within(capture(number, size), Origin::default(), 10, 10);
        }
        assert_eq!(queue.bytes, 8);
        assert_eq!(firsts(&mut queue), (vec![2, 3], 1));
        queue.push_within(capture(4, 4), Origin::default(), 10, 10);
        queue.push_within(capture(5, 11), Origin::default(), 10, 10);
        assert_eq!(firsts(&mut queue), (vec![5], 1));
        assert_eq!(queue.bytes, 0);
    }

    fn read(formats: &[ClipboardFormat]) -> Capture {
        let read = |format: &ClipboardFormat| CapturedFormat { format: *format, bytes: vec![1; 4] };
        Capture { formats: formats.iter().map(read).collect(), ..Capture::default() }
    }

    #[test]
    fn new_rules_take_out_what_they_leave_out_and_a_pause_takes_everything() {
        let owned = |path: &str| Origin {
            owners: vec![Owner { window: 1, process: 1, program: Some(path.to_owned()) }],
            ..Origin::default()
        };
        let mut queue = CaptureQueue::default();
        queue.push(read(&[Text, Html]), owned(r"C:\a\vault.exe"));
        queue.push(read(&[Text, Html]), owned(r"C:\a\notepad.exe"));
        queue.push(read(&[Dib]), owned(r"C:\a\notepad.exe"));
        queue.keep_within(&WatchRules { keep_rich: true, excluded: vec!["vault.exe".to_owned()], ..WatchRules::default() });
        assert_eq!((queue.waiting.len(), queue.bytes), (1, 8), "neither the excluded copy nor the image");
        queue.keep_within(&WatchRules::default());
        assert_eq!((queue.waiting.len(), queue.bytes), (1, 4), "no longer its markup");
        queue.keep_within(&WatchRules { paused: true, ..WatchRules::default() });
        assert_eq!((queue.bytes, firsts(&mut queue)), (0, (vec![], 0)), "counted nowhere");
    }
}
