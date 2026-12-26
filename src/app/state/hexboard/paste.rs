//! Pasting an item of the history: its content is unsealed on the store's
//! worker, put on the clipboard by the watch's thread, and pasted with keys
//! into the window that was in front before Hexway took the focus. Each step
//! is an answer or a tick of a short timer, so nothing here waits. When the
//! keys may not go (`plan_paste`) the item stays on the clipboard, and the end
//! says why. The app's own side of it is `paste_glue`.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::copy_writer::{NotReady, Unsealed};
use super::history_clock::Moment;
use super::watch_host::{HexboardSide, Watching};
use crate::hexboard::{Front, NotPasted, PasteFacts, PasteStep, plan_paste};
use crate::platform::{CapturedFormat, ForeignWindow, Foreground, PasteRefused, WatchRefused, WriteFailure, WriteOrder};

/// How long after the pick an item may still take the clipboard.
const WRITE_LIMIT: Duration = Duration::from_secs(2);
/// How much longer the answer to a write begun in time is waited for.
const ANSWER_LIMIT: Duration = Duration::from_secs(3);

/// The window a paste goes to.
#[derive(Clone, Copy, Debug)]
pub(super) struct PasteTarget {
    pub(super) window: ForeignWindow,
    /// It runs as administrator, and drops the keys of a program that does not.
    pub(super) elevated: bool,
}

/// What a paste asks of the desktop and does to it.
pub(super) trait Desk {
    fn front(&self) -> Foreground;
    fn is_alive(&self, window: ForeignWindow) -> bool;
    fn win_held(&self) -> bool;
    /// The clipboard's sequence number.
    fn sequence(&self) -> u32;
    /// Give the focus back to `window`.
    fn hand_back(&self, window: ForeignWindow);
    /// Press Ctrl+V for `window`.
    fn press(&self, window: ForeignWindow) -> Result<(), PasteRefused>;
}

enum Stage {
    Unsealing,
    /// Unsealed, and not handed to the clipboard's thread yet.
    Ready(Vec<CapturedFormat>),
    Writing,
    /// On the clipboard, whose sequence number was then this; 0 when another
    /// copy has taken its place already.
    Written(u32),
    /// It is not on the clipboard: the next step ends the paste.
    Refused(NotWritten),
}

/// The paste under way.
pub(super) struct Paste {
    serial: u64,
    item: u64,
    target: Option<PasteTarget>,
    asked: Instant,
    /// The clipboard's sequence number at the pick.
    since: u32,
    stage: Stage,
    /// How many of the item's files are gone, and how many are there.
    skipped: usize,
    files: usize,
    /// Another program's window came in front since the pick.
    strayed: bool,
}

/// Why the item is not on the clipboard.
#[derive(Debug)]
pub(super) enum NotWritten {
    NotReady(NotReady),
    Failed(WriteFailure),
    NoWriter(WatchRefused),
    /// The history's worker does not run.
    NoStore,
    /// No answer came: whether it is there is not known.
    Unanswered,
}

/// How a paste ended.
#[derive(Debug)]
pub(super) enum PasteEnd {
    Pasted,
    /// On the clipboard, and no key was pressed.
    Copied(NotPasted),
    NotWritten(NotWritten),
}

/// The end of a paste, for the person to be told.
#[derive(Debug)]
pub(super) struct PasteReport {
    pub(super) end: PasteEnd,
    /// How many of the item's files are gone, and how many were there.
    pub(super) skipped: usize,
    pub(super) files: usize,
}

impl Display for NotWritten {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            NotWritten::NotReady(NotReady::Sealed(error)) => write!(formatter, "{error}"),
            NotWritten::NotReady(reason) => write!(formatter, "{reason:?}"),
            NotWritten::Failed(failure) => write!(formatter, "{failure}"),
            NotWritten::NoWriter(refused) => write!(formatter, "{refused}"),
            NotWritten::NoStore | NotWritten::Unanswered => write!(formatter, "{self:?}"),
        }
    }
}

impl HexboardSide {
    /// Paste the item `id` into the window remembered, or its text alone when
    /// `plain`. The focus goes back at once: the write needs none, and the
    /// window has it again by the time the keys may go. A paste under way is
    /// given up for this one.
    pub(super) fn begin_paste(&mut self, id: u64, plain: bool, desk: &dyn Desk, now: Instant) -> Result<(), PasteReport> {
        let since = desk.sequence();
        let target = self.paste_target.take();
        self.paste = None;
        if let Some(target) = target {
            desk.hand_back(target.window);
        }
        self.paste_serial += 1;
        let serial = self.paste_serial;
        let asked = self.store.as_ref().is_some_and(|store| store.unseal(serial, id, plain, now + WRITE_LIMIT));
        if self.quitting || !asked {
            self.release_writer(None);
            return Err(PasteReport { end: PasteEnd::NotWritten(NotWritten::NoStore), skipped: 0, files: 0 });
        }
        let stage = Stage::Unsealing;
        self.paste = Some(Paste { serial, item: id, target, asked: now, since, stage, skipped: 0, files: 0, strayed: false });
        Ok(())
    }

    /// The store read the content asked for by the paste numbered `serial`.
    pub(super) fn take_unsealed(&mut self, serial: u64, content: Result<Unsealed, NotReady>) {
        let Some(paste) = self.paste.as_mut().filter(|paste| paste.serial == serial) else {
            return;
        };
        match content {
            Ok(Unsealed { formats, skipped, files }) => {
                (paste.skipped, paste.files) = (skipped, files);
                paste.stage = Stage::Ready(formats);
            }
            Err(reason) => paste.stage = Stage::Refused(NotWritten::NotReady(reason)),
        }
    }

    /// Hand an item just unsealed to the clipboard's thread: the watch's, or
    /// one `start` runs for this alone while none does.
    pub(super) fn order_write(&mut self, start: impl FnOnce() -> Result<Box<dyn Watching>, WatchRefused>) {
        let Some(paste) = self.paste.as_mut().filter(|paste| matches!(paste.stage, Stage::Ready(_))) else {
            return;
        };
        let Stage::Ready(formats) = std::mem::replace(&mut paste.stage, Stage::Writing) else {
            return;
        };
        let Paste { serial, item, since, asked, .. } = *paste;
        let order = WriteOrder { serial, item, formats, since, until: asked + WRITE_LIMIT };
        if let Some(watch) = self.watch.as_ref().filter(|watch| !watch.has_failed()) {
            watch.write(order);
            // One left from a paste before recording went on.
            return self.release_writer(None);
        }
        if self.writer.as_ref().is_none_or(|writer| writer.has_failed()) {
            match start() {
                Ok(writer) => self.release_writer(Some(writer)),
                Err(refused) => {
                    paste.stage = Stage::Refused(NotWritten::NoWriter(refused));
                    return;
                }
            }
        }
        if let Some(writer) = &self.writer {
            writer.write(order);
        }
    }

    /// Take the answers of the clipboard's thread. Each item written moves to
    /// the front of the list, whatever became of its paste.
    pub(super) fn take_written(&mut self, at: Moment) {
        let answers: Vec<_> = self.watch.iter().chain(&self.writer).flat_map(|watch| watch.take_written()).collect();
        for answer in answers {
            if let (Ok(_), Some(store)) = (answer.result, &self.store) {
                store.note_use(answer.item, at);
            }
            if let Some(paste) = self.paste.as_mut().filter(|paste| paste.serial == answer.serial) {
                paste.stage = match answer.result {
                    Ok(sequence) => Stage::Written(sequence),
                    Err(failure) => Stage::Refused(NotWritten::Failed(failure)),
                };
            }
        }
    }

    /// Do what the paste under way needs now. Returns how it ended, once it
    /// did.
    pub(super) fn step_paste(&mut self, desk: &dyn Desk, now: Instant) -> Option<PasteReport> {
        let end = self.paste.as_mut()?.step(desk, now)?;
        let Paste { skipped, files, .. } = self.paste.take()?;
        self.release_writer(None);
        Some(PasteReport { end, skipped, files })
    }

    /// Whether an item handed to the clipboard's thread is still to be
    /// answered for.
    pub(super) fn is_writing(&self) -> bool {
        self.paste.as_ref().is_some_and(|paste| matches!(paste.stage, Stage::Writing))
    }

    /// Have `next` for the writer, letting the one there go.
    fn release_writer(&mut self, next: Option<Box<dyn Watching>>) {
        if let Some(writer) = std::mem::replace(&mut self.writer, next) {
            writer.let_go();
        }
    }
}

impl Paste {
    fn step(&mut self, desk: &dyn Desk, now: Instant) -> Option<PasteEnd> {
        let elapsed = now.saturating_duration_since(self.asked);
        let front = self.target.map(|target| self.front(target.window, desk));
        let written = match std::mem::replace(&mut self.stage, Stage::Writing) {
            Stage::Refused(reason) => return Some(PasteEnd::NotWritten(reason)),
            Stage::Written(sequence) => {
                self.stage = Stage::Written(sequence);
                sequence
            }
            _ if elapsed >= WRITE_LIMIT + ANSWER_LIMIT => return Some(PasteEnd::NotWritten(NotWritten::Unanswered)),
            stage => {
                self.stage = stage;
                return None;
            }
        };
        let (Some(target), Some(front)) = (self.target, front) else {
            return Some(PasteEnd::Copied(NotPasted::NoTarget));
        };
        let facts = PasteFacts {
            written: true,
            holds_item: written != 0 && desk.sequence() == written,
            front,
            elevated: target.elevated,
            win_held: desk.win_held(),
            elapsed,
        };
        match plan_paste(facts) {
            PasteStep::Wait => None,
            PasteStep::Chip(reason) => Some(PasteEnd::Copied(reason)),
            PasteStep::Inject => match desk.press(target.window) {
                Ok(()) => Some(PasteEnd::Pasted),
                // Pressed since it was asked: waited for, within the bound.
                Err(PasteRefused::WinKeyHeld) => None,
                Err(PasteRefused::NotInFront) => Some(PasteEnd::Copied(NotPasted::AnotherWindow)),
                Err(PasteRefused::NotResponding) => Some(PasteEnd::Copied(NotPasted::NotResponding)),
                Err(PasteRefused::KeysRefused(_)) => Some(PasteEnd::Copied(NotPasted::KeysRefused)),
            },
        }
    }

    /// What is in front, for a paste into `target`. Another program's window
    /// seen once is remembered: the person went there, and coming back is no
    /// ask to paste.
    fn front(&mut self, target: ForeignWindow, desk: &dyn Desk) -> Front {
        let front = desk.front();
        self.strayed |= matches!(front, Foreground::Window(window) if window != target.bits());
        match front {
            _ if !desk.is_alive(target) => Front::Gone,
            _ if self.strayed => Front::Other,
            Foreground::Window(_) => Front::Target,
            Foreground::Nothing | Foreground::Hexway => Front::NotYet,
        }
    }
}
