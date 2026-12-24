//! The watch's loop, over any clipboard and any way of waiting: a burst of
//! changes settles, the copy is judged with the clipboard closed, then opened
//! only for as long as its formats take to copy. Nothing else is waited on
//! while it is open. The rules can change at any moment, so they are read
//! again at each step, and last under the queue's lock as the copy is handed
//! over. An item to put back on the clipboard goes between two looks
//! (`write_turn`).

// -- Std Imports --
use std::cell::Cell;
use std::sync::atomic::Ordering;
use std::time::Duration;

// -- Crate Imports --
use super::last_copy::LastCopy;
use super::markers::{kept_out, kept_out_when_open};
use super::owner::Origin;
use super::read::{Capture, Reading, read_copy};
use super::rules::decide;
use super::source::{ClipboardSource, Marker, Opened};
use super::write::{ClipboardWriter, ReadyWrite};
use super::write_turn::SameCopy;
use super::Shared;
use crate::platform::SystemEvent;
use crate::platform::capture::open_with_schedule;

/// How long the clipboard must stay unchanged before it is read: a program
/// may open it twice for one copy.
const QUIET: Duration = Duration::from_millis(30);
/// How many changes one burst waits through, so a program that never pauses
/// is still read.
const MOST_CHANGES: usize = 16;
/// The pauses between the tries to open a clipboard another program holds.
pub(super) const OPEN_PAUSES: [Duration; 5] = [
    Duration::from_millis(15),
    Duration::from_millis(30),
    Duration::from_millis(60),
    Duration::from_millis(120),
    Duration::from_millis(240),
];
/// `ERROR_CANCELLED`: ends the tries when the copy is no longer the one
/// judged, or the watch stops.
pub(super) const GIVEN_UP: u32 = 1223;

/// Why a wait of the watch ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Woken {
    /// The clipboard changed, or is to be looked at.
    Changed,
    TimedOut,
    /// An item waits to be written; only a wait without a limit says so.
    Asked,
    Stopped,
}

/// How the watch waits for the next change, `limit` at most, or for as long
/// as it takes.
pub(super) trait ChangeWait {
    fn wait(&self, limit: Option<Duration>) -> Woken;
}

/// How one look at the clipboard ended.
enum Look {
    Read(Capture),
    /// The rules or a marker leave it out; why is said nowhere.
    LeftOut,
    /// Nothing new, or nothing the history reads.
    Nothing,
    /// The rules allow it and it could not be read.
    Lost,
    /// The clipboard changed since it was judged.
    Newer,
    Stopped,
}

/// Read each change until the stop, leaving the captures in `shared` and
/// calling `wake` after each, after each copy lost and after each item to
/// write. `seen` is the sequence number of what the clipboard held as the
/// watch began, which is never read.
pub(super) fn watch_clipboard(
    shared: &Shared,
    (clipboard, writer): (&dyn ClipboardSource, &dyn ClipboardWriter),
    changes: &dyn ChangeWait,
    wake: &dyn Fn(SystemEvent),
    seen: u32,
) {
    // Its program may still render it, long after this.
    let mut origin = Origin::default();
    origin.note(clipboard);
    let last = Some(LastCopy::now(clipboard, origin, true));
    let mut watcher = Watcher { shared, clipboard, writer, changes, wake, seen, last, same: SameCopy::numbered(seen), write: None };
    if watcher.is_settled() {
        watcher.last = None;
    }
    watcher.run();
}

pub(super) struct Watcher<'a> {
    pub(super) shared: &'a Shared,
    pub(super) clipboard: &'a dyn ClipboardSource,
    pub(super) writer: &'a dyn ClipboardWriter,
    pub(super) changes: &'a dyn ChangeWait,
    pub(super) wake: &'a dyn Fn(SystemEvent),
    /// The sequence number of the last copy looked at.
    pub(super) seen: u32,
    /// That copy, while a change may still be it.
    pub(super) last: Option<LastCopy>,
    /// The numbers the clipboard had with that copy on it.
    pub(super) same: SameCopy,
    /// An item to write once a newer copy was looked at.
    pub(super) write: Option<ReadyWrite>,
}

impl Watcher<'_> {
    fn run(mut self) {
        let mut newer = false;
        loop {
            if !std::mem::take(&mut newer) {
                match self.changes.wait(None) {
                    Woken::Changed => {}
                    Woken::TimedOut => continue,
                    Woken::Asked if self.is_up_to_date() => {
                        newer = self.write_waiting();
                        continue;
                    }
                    // The item would take the place of a copy nobody looked at.
                    Woken::Asked => {}
                    Woken::Stopped => return,
                }
            }
            let mut origin = Origin::default();
            origin.note(self.clipboard);
            for _ in 1..MOST_CHANGES {
                match self.changes.wait(Some(QUIET)) {
                    Woken::Changed => origin.note(self.clipboard),
                    Woken::TimedOut | Woken::Asked => break,
                    Woken::Stopped => return,
                }
            }
            origin.note(self.clipboard);
            match self.look(&mut origin) {
                Look::Newer => newer = true,
                Look::Stopped => return,
                look => {
                    self.settle(look, origin);
                    newer = self.write_waiting();
                }
            }
        }
    }

    /// Whether nothing changed since the last look. Without a sequence number
    /// a change after the judging would go unseen, so none is looked for.
    pub(super) fn is_up_to_date(&self) -> bool {
        [0, self.seen].contains(&self.clipboard.sequence())
    }

    /// Look at what the clipboard holds when it changed since the last look.
    /// What was seen of the last copy joins `origin` when this is still it.
    fn look(&mut self, origin: &mut Origin) -> Look {
        if self.is_up_to_date() {
            return Look::Nothing;
        }
        let sequence = self.clipboard.sequence();
        let before = std::mem::replace(&mut self.seen, sequence);
        self.same = SameCopy::numbered(sequence);
        let cleared = self.shared.cleared.swap(false, Ordering::SeqCst);
        let previous = self.last.take();
        let moved = sequence.wrapping_sub(before);
        if let Some(last) = previous.as_ref().filter(|last| last.is_still_there(self.clipboard, origin, moved)) {
            if last.left_out || cleared {
                self.last = previous.filter(|_| !self.is_settled());
                return Look::Nothing;
            }
            origin.join(&last.origin);
        }
        let look = self.judge_and_read(sequence, origin);
        if let Look::Newer = look {
            // The next look measures the whole change from the same place.
            self.seen = before;
            self.last = previous;
        } else if !self.is_settled() {
            let left_out = matches!(look, Look::LeftOut);
            self.last = Some(LastCopy::now(self.clipboard, origin.clone(), left_out));
        }
        look
    }

    /// Whether the copy looked at can no longer be rendered: nobody owns the
    /// clipboard, and all its owner did as it went was seen.
    fn is_settled(&self) -> bool {
        self.clipboard.owner().is_none() && self.clipboard.sequence() == self.seen
    }

    /// Judge the copy numbered `sequence` and read it when the rules allow.
    fn judge_and_read(&mut self, sequence: u32, origin: &Origin) -> Look {
        let (shared, clipboard) = (self.shared, self.clipboard);
        let verdict = || decide(&*shared.rules()?, false, origin);
        // One that names an item may be that item put back. Its name is read
        // whatever keeps the rest out; what it is, the history knows.
        let named = self.writer.names_item();
        let barred = kept_out(clipboard) || verdict().is_none();
        if barred && !named {
            return Look::LeftOut;
        }
        // What was judged may be gone by the time the clipboard opens.
        let judged = || clipboard.sequence() == sequence;
        let stopped = Cell::new(false);
        let opened = open_with_schedule(
            &OPEN_PAUSES,
            || if stopped.get() || !judged() || clipboard.owner_hung() { Err(GIVEN_UP) } else { clipboard.open() },
            |pause| stopped.set(self.changes.wait(Some(pause)) == Woken::Stopped),
        );
        if stopped.get() {
            return Look::Stopped;
        }
        if opened.is_err() {
            return if !judged() {
                Look::Newer
            } else if barred || clipboard.carries(Marker::HistoryAllowed) {
                // Its marker could not be read, which counts as a no.
                Look::LeftOut
            } else {
                Look::Lost
            };
        }
        let open = Opened(clipboard);
        let since = clipboard.clock();
        if !judged() {
            return Look::Newer;
        }
        let item = named.then(|| self.writer.named_item()).flatten();
        let left_out = || item.map_or(Look::LeftOut, |item| Look::Read(Capture::of_item(item)));
        // Asked again: a program still writing as the copy was judged may have
        // marked it since without the sequence number moving.
        if barred || kept_out_when_open(clipboard) {
            return left_out();
        }
        let Some(rules) = shared.rules() else {
            return Look::LeftOut;
        };
        let reading = read_copy(clipboard, rules.most_item_bytes, since, &verdict, &|| shared.stopping());
        // Rendering a format late moves the number too. Nobody else can
        // change the clipboard before it closes, so all of that is this copy.
        self.seen = clipboard.sequence();
        self.same.go_to(self.seen);
        drop(open);
        if shared.stopping() {
            return Look::Stopped;
        }
        match reading {
            Reading::Read(capture) => Look::Read(Capture { written_back: item, ..capture }),
            Reading::LeftOut => left_out(),
            Reading::Nothing => Look::Nothing,
            Reading::Lost => Look::Lost,
        }
    }

    /// Hand over what a look gave, when the rules still allow it.
    fn settle(&mut self, look: Look, origin: Origin) {
        let capture = match look {
            Look::Read(capture) => Some(Capture { source: origin.source(), ..capture }),
            Look::Lost => None,
            _ => return,
        };
        let Ok(mut queue) = self.shared.queue.lock() else {
            return;
        };
        // Read under the queue's lock: rules set after this clear the queue
        // themselves, and wait for it.
        let set = self.shared.rules().and_then(|rules| decide(&rules, false, &origin));
        let kept = match (set, capture) {
            (Some(set), Some(capture)) => capture.within(set).map(Some),
            (set, None) => set.map(|_| None),
            (None, _) => None,
        };
        match kept {
            Some(Some(capture)) => queue.push(capture, origin),
            Some(None) => queue.lose(),
            None => {
                drop(queue);
                if let Some(last) = &mut self.last {
                    last.left_out = true;
                }
                return;
            }
        }
        drop(queue);
        (self.wake)(SystemEvent::ClipboardCaptured);
    }
}
