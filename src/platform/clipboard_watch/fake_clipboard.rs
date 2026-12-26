//! A clipboard for the watch's tests, which never touch the real one: what it
//! offers and who owns it are set by the test, and every call that opens,
//! reads, writes or closes it is recorded in order.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::time::Duration;

// -- Crate Imports --
use super::owner::Owner;
use super::source::{ClipboardFormat, ClipboardSource, Marker, Taken};
use super::write::{ClipboardWriter, Part, ReadyPart};
use crate::platform::clipboard::ClipboardBlock;

/// The sequence number as a test's watch begins.
pub(super) const AT_START: u32 = 1;

/// One call that touches what the clipboard holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Call {
    Open,
    Close,
    MarkerValue(Marker),
    /// A format, and the most bytes it may have.
    Read(ClipboardFormat, usize),
    Empty,
    Put(Part),
}

pub(super) type During = Box<dyn Fn(&FakeClipboard) + Send>;

#[derive(Default)]
pub(super) struct FakeClipboard {
    /// The sequence number, which a test moves to change the clipboard.
    pub(super) sequence: Cell<u32>,
    pub(super) owner: RefCell<Option<Owner>>,
    /// The owner is not responding.
    pub(super) hung: Cell<bool>,
    /// The last owner's window is gone.
    pub(super) gone: Cell<bool>,
    /// The last owner's window handles no message.
    pub(super) silent: Cell<bool>,
    /// The one window that answers though the others are silent.
    pub(super) answering: Cell<Option<isize>>,
    /// How often a window was asked for an answer.
    pub(super) pings: Cell<usize>,
    /// Runs inside each of those, before the answer.
    pub(super) on_ping: Option<During>,
    /// How many formats Windows lists.
    pub(super) listed: Cell<u32>,
    pub(super) remote: Cell<bool>,
    pub(super) clock: Cell<Duration>,
    pub(super) front: RefCell<Option<String>>,
    /// The Windows error codes of the next opens; past them each succeeds.
    pub(super) refusals: RefCell<Vec<u32>>,
    /// Runs inside each open that succeeds.
    pub(super) on_open: Option<During>,
    /// Runs as the number is asked for, before the answer.
    pub(super) on_sequence: Option<During>,
    /// Run as the owner, or the count of formats, is asked for, before the
    /// answer.
    pub(super) on_owner: Option<During>,
    pub(super) on_listed: Option<During>,
    /// Runs inside each read of a format.
    pub(super) on_read: Option<During>,
    /// The item it names; the inner `None` when its name does not read.
    pub(super) item: Cell<Option<Option<u64>>>,
    /// The error code of taking memory, of emptying, and of the put that many
    /// puts from now.
    pub(super) no_memory: Cell<Option<u32>>,
    pub(super) not_emptied: Cell<Option<u32>>,
    pub(super) not_put: Cell<Option<(usize, u32)>>,
    /// Every part made ready, with its bytes; a part's number is its place.
    pub(super) made: RefCell<Vec<(Part, Vec<u8>)>>,
    emptied: Cell<bool>,
    formats: Vec<(ClipboardFormat, Option<Vec<u8>>)>,
    markers: RefCell<Vec<(Marker, Option<u32>)>>,
    calls: RefCell<Vec<Call>>,
    open: Cell<bool>,
}

impl FakeClipboard {
    pub(super) fn with_text(text: &str) -> FakeClipboard {
        let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        FakeClipboard::default().offering(ClipboardFormat::Text, &bytes)
    }

    /// Owned by window `window` of the program at `path`.
    pub(super) fn own(&self, window: isize, path: &str) {
        *self.owner.borrow_mut() = Some(Owner { window, process: 1, program: Some(path.to_owned()) });
    }

    pub(super) fn offering(mut self, format: ClipboardFormat, bytes: &[u8]) -> FakeClipboard {
        // Windows derives three formats from a text, and two from an image.
        self.listed.set(self.listed.get() + match format {
            ClipboardFormat::Text => 4,
            ClipboardFormat::Dib | ClipboardFormat::DibV5 => 3,
            _ => 1,
        });
        self.formats.push((format, Some(bytes.to_vec())));
        self
    }

    /// `format` is offered and its program never renders it.
    pub(super) fn unreadable(mut self, format: ClipboardFormat) -> FakeClipboard {
        self.formats.push((format, None));
        self
    }

    pub(super) fn marked(self, marker: Marker, value: Option<u32>) -> FakeClipboard {
        self.mark(marker, value);
        self
    }

    /// The number moves as Windows moves it for a new copy: once as the
    /// clipboard is emptied, and once for each format listed.
    pub(super) fn copy_anew(&self) {
        self.emptied.set(false);
        self.item.set(None);
        self.sequence.set(self.sequence.get().max(AT_START) + 1 + self.listed.get());
    }

    pub(super) fn mark(&self, marker: Marker, value: Option<u32>) {
        self.markers.borrow_mut().push((marker, value));
    }

    pub(super) fn unmark(&self) {
        self.markers.borrow_mut().clear();
    }

    pub(super) fn calls(&self) -> Vec<Call> {
        self.calls.borrow().clone()
    }

    pub(super) fn is_open(&self) -> bool {
        self.open.get()
    }

    fn note(&self, call: Call) {
        self.calls.borrow_mut().push(call);
    }
}

impl ClipboardWriter for FakeClipboard {
    fn make_ready(&self, part: Part, bytes: &[u8]) -> Result<ReadyPart, u32> {
        if let Some(code) = self.no_memory.get() {
            return Err(code);
        }
        let mut made = self.made.borrow_mut();
        made.push((part, bytes.to_vec()));
        Ok(ReadyPart { number: made.len() as u32 - 1, block: ClipboardBlock::holding(bytes).map_err(|_| 0u32)? })
    }

    fn empty(&self) -> Result<(), u32> {
        assert!(self.open.get(), "emptied while closed");
        self.note(Call::Empty);
        if let Some(code) = self.not_emptied.get() {
            return Err(code);
        }
        self.emptied.set(true);
        self.item.set(None);
        self.sequence.set(self.sequence.get() + 1);
        Ok(())
    }

    fn put(&self, ready: ReadyPart) -> Result<(), u32> {
        assert!(self.open.get(), "put while closed");
        let (part, bytes) = self.made.borrow()[ready.number as usize].clone();
        match self.not_put.get() {
            Some((0, code)) => return Err(code),
            left => self.not_put.set(left.map(|(left, code)| (left - 1, code))),
        }
        self.note(Call::Put(part));
        self.sequence.set(self.sequence.get() + 1);
        if part == Part::Origin {
            self.item.set(Some(Some(u64::from_le_bytes(bytes.try_into().unwrap()))));
        }
        Ok(())
    }

    fn names_item(&self) -> bool {
        self.item.get().is_some()
    }

    fn named_item(&self) -> Option<u64> {
        assert!(self.open.get(), "read while closed");
        self.item.get()?
    }
}

impl ClipboardSource for FakeClipboard {
    fn sequence(&self) -> u32 {
        if let Some(during) = &self.on_sequence {
            during(self);
        }
        self.sequence.get()
    }

    fn offers(&self, format: ClipboardFormat) -> bool {
        !self.emptied.get() && self.formats.iter().any(|(offered, _)| *offered == format)
    }

    fn carries(&self, marker: Marker) -> bool {
        self.markers.borrow().iter().any(|(carried, _)| *carried == marker)
    }

    fn owner(&self) -> Option<Owner> {
        if let Some(during) = &self.on_owner {
            during(self);
        }
        self.owner.borrow().clone()
    }

    fn owner_hung(&self) -> bool {
        self.hung.get()
    }

    fn window_answers(&self, owner: &Owner) -> bool {
        assert!(!self.open.get(), "nobody is waited for while it is open");
        self.pings.set(self.pings.get() + 1);
        if let Some(during) = &self.on_ping {
            during(self);
        }
        !self.gone.get() && (!self.silent.get() || self.answering.get() == Some(owner.window))
    }

    fn listed(&self) -> u32 {
        if let Some(during) = &self.on_listed {
            during(self);
        }
        self.listed.get()
    }

    fn clock(&self) -> Duration {
        self.clock.get()
    }

    fn front(&self) -> Option<String> {
        self.front.borrow().clone()
    }

    fn remote_session(&self) -> bool {
        self.remote.get()
    }

    fn open(&self) -> Result<(), u32> {
        self.note(Call::Open);
        assert!(!self.open.get(), "opened twice");
        let mut refusals = self.refusals.borrow_mut();
        if !refusals.is_empty() {
            return Err(refusals.remove(0));
        }
        drop(refusals);
        self.open.set(true);
        if let Some(during) = &self.on_open {
            during(self);
        }
        Ok(())
    }

    fn close(&self) {
        self.note(Call::Close);
        assert!(self.open.replace(false), "closed without an open");
    }

    fn marker_value(&self, marker: Marker) -> Option<u32> {
        self.note(Call::MarkerValue(marker));
        self.markers.borrow().iter().find(|(carried, _)| *carried == marker)?.1
    }

    fn read(&self, format: ClipboardFormat, most: usize) -> Taken {
        self.note(Call::Read(format, most));
        if let Some(during) = &self.on_read {
            during(self);
        }
        match self.formats.iter().find(|(offered, _)| *offered == format) {
            Some((_, Some(bytes))) if bytes.len() > most => Taken::TooLarge(bytes.len()),
            Some((_, Some(bytes))) => Taken::Bytes(bytes.clone()),
            _ => Taken::Unreadable,
        }
    }
}
