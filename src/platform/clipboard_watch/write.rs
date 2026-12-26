//! Putting an item of the history back on the clipboard, on the watch's own
//! thread. Every format is there from the start, none on request: a request
//! would find Hexway gone, or busy. The memory they need is taken before the
//! clipboard is opened, so what can fail does so while the clipboard still
//! holds what it did; only a refusal once it is emptied loses that, and it is
//! then left empty rather than with a part of the item.
//!
//! The item goes with a format of Hexway's own that names it, so the watch
//! never takes it for a new copy, and with the two that keep it off the cloud
//! clipboard and out of Windows' own history.

// -- Std Imports --
use std::cell::Cell;
use std::fmt::{self, Display, Formatter};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::System::DataExchange::EmptyClipboard;
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::read::CapturedFormat;
use super::source::{ClipboardFormat, ClipboardSource, Opened, WindowsClipboard, is_offered, registered, with_block};
use super::watch_loop::{GIVEN_UP, OPEN_PAUSES, Woken};
use crate::platform::capture::{CLIPBOARD_HELD, CopyFailure, open_with_schedule};
use crate::platform::clipboard::ClipboardBlock;
use crate::platform::clipboard::reach::{CLOUD_UPLOAD, HISTORY_ALLOWED};
use crate::platform::{Error, most_recent_error_code};

/// Holds the number of the item, eight bytes.
const ORIGIN: PCWSTR = w!("Hexway.Hexboard.Origin");
const DROP_EFFECT: PCWSTR = w!("Preferred DropEffect");
/// `DROPEFFECT_COPY`: files go back as a copy, never as the move they may
/// have been cut for.
const COPY_EFFECT: u32 = 1;

/// An item to put on the clipboard.
#[derive(Debug)]
pub struct WriteOrder {
    /// Given back in the answer.
    pub serial: u64,
    /// The item's number in the history.
    pub item: u64,
    /// Text and markup without their NUL.
    pub formats: Vec<CapturedFormat>,
    /// The clipboard's sequence number as the item was picked: a copy made
    /// since stays, and the item is not written.
    pub since: u32,
    /// Not written once this has passed: the person may have done something
    /// else since.
    pub until: Instant,
}

/// Why an item was not put on the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteFailure {
    /// Another program held the clipboard, or its owner did not respond,
    /// through every try. It holds what it did.
    Busy,
    /// Its time had passed, or the watch was ending. It holds what it did.
    Late,
    /// Something was copied since the item was picked. It holds that copy.
    Overtaken,
    /// Windows refused, with its error code. It holds what it did.
    Refused(u32),
    /// Windows refused once the clipboard was emptied: what it held is gone,
    /// and it holds nothing.
    Emptied(u32),
}

impl Display for WriteFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            WriteFailure::Busy => formatter.write_str("another program is using the clipboard"),
            WriteFailure::Late => formatter.write_str("the clipboard came free too late"),
            WriteFailure::Overtaken => formatter.write_str("something else was copied since"),
            WriteFailure::Refused(code) => write!(formatter, "the clipboard refused (error 0x{code:08X})"),
            WriteFailure::Emptied(code) => write!(formatter, "the clipboard refused after it was emptied (error 0x{code:08X})"),
        }
    }
}

/// How an order ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteAnswer {
    pub serial: u64,
    pub item: u64,
    /// The clipboard's sequence number with the item on it, or 0 when another
    /// copy has taken its place already.
    pub result: Result<u32, WriteFailure>,
}

/// One format put on the clipboard for an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    KeepLocal,
    KeepOutOfHistory,
    Origin,
    CopyEffect,
    Content(ClipboardFormat),
}

/// A format's number and its memory, ready for the clipboard.
pub(super) struct ReadyPart {
    pub(super) number: u32,
    pub(super) block: ClipboardBlock,
}

/// The calls that put an item on the clipboard and know it again.
pub(super) trait ClipboardWriter {
    /// Take the memory `part` needs. The clipboard is not touched.
    fn make_ready(&self, part: Part, bytes: &[u8]) -> Result<ReadyPart, u32>;
    /// Empty the open clipboard, which the watch's window then owns.
    fn empty(&self) -> Result<(), u32>;
    fn put(&self, ready: ReadyPart) -> Result<(), u32>;
    /// Whether the clipboard names an item. It is not opened.
    fn names_item(&self) -> bool;
    /// The item the open clipboard names.
    fn named_item(&self) -> Option<u64>;
}

impl ClipboardWriter for WindowsClipboard {
    fn make_ready(&self, part: Part, bytes: &[u8]) -> Result<ReadyPart, u32> {
        let number = match part {
            Part::KeepLocal => registered(CLOUD_UPLOAD)?,
            Part::KeepOutOfHistory => registered(HISTORY_ALLOWED)?,
            Part::Origin => registered(ORIGIN)?,
            Part::CopyEffect => registered(DROP_EFFECT)?,
            Part::Content(format) => self.number_of(format),
        };
        Ok(ReadyPart { number, block: ClipboardBlock::holding(bytes).map_err(code_of)? })
    }

    fn empty(&self) -> Result<(), u32> {
        // SAFETY: empties the clipboard this thread has open; without one the
        // call only fails.
        unsafe { EmptyClipboard() }.map_err(|_| most_recent_error_code())
    }

    fn put(&self, ready: ReadyPart) -> Result<(), u32> {
        ready.block.put(ready.number).map_err(code_of)
    }

    fn names_item(&self) -> bool {
        registered(ORIGIN).is_ok_and(is_offered)
    }

    fn named_item(&self) -> Option<u64> {
        with_block(registered(ORIGIN).ok()?, |bytes| bytes.first_chunk().copied().map(u64::from_le_bytes))?
    }
}

fn code_of(error: Error) -> u32 {
    match error {
        Error::ClipboardFailed(code) => code,
        _ => 0,
    }
}

/// An order whose memory is taken. Dropping it frees that memory.
pub(super) struct ReadyWrite {
    pub(super) serial: u64,
    pub(super) item: u64,
    pub(super) since: u32,
    until: Instant,
    parts: Vec<ReadyPart>,
}

/// Take the memory of `order`. Each format's own copy goes as its block is
/// filled. The marks come first, so the content is never there without them.
pub(super) fn ready_write(writer: &dyn ClipboardWriter, order: WriteOrder) -> Result<ReadyWrite, WriteFailure> {
    let WriteOrder { serial, item, formats, since, until } = order;
    let ready = |part, bytes: &[u8]| writer.make_ready(part, bytes).map_err(WriteFailure::Refused);
    let mut parts = vec![
        ready(Part::KeepLocal, &0u32.to_le_bytes())?,
        ready(Part::KeepOutOfHistory, &0u32.to_le_bytes())?,
        ready(Part::Origin, &item.to_le_bytes())?,
    ];
    for CapturedFormat { format, mut bytes } in formats {
        match format {
            ClipboardFormat::Text => bytes.extend([0, 0]),
            ClipboardFormat::Html | ClipboardFormat::Rtf => bytes.push(0),
            ClipboardFormat::Files => parts.push(ready(Part::CopyEffect, &COPY_EFFECT.to_le_bytes())?),
            ClipboardFormat::Png | ClipboardFormat::DibV5 | ClipboardFormat::Dib => {}
        }
        parts.push(ready(Part::Content(format), &bytes)?);
    }
    Ok(ReadyWrite { serial, item, since, until, parts })
}

/// Why `write` did not write.
pub(super) enum NotDone {
    Failed(WriteFailure),
    /// The watch has not looked at what the clipboard holds: it does first, or
    /// that copy would be lost to the history.
    Newer(ReadyWrite),
}

/// Put `write` on the clipboard, which held the copy numbered `seen` when the
/// watch last looked, and holds the one numbered `picked_over` unless
/// something was copied since the pick. `pause` waits between two tries.
pub(super) fn write(
    (clipboard, writer): (&dyn ClipboardSource, &dyn ClipboardWriter),
    write: ReadyWrite,
    (seen, picked_over): (u32, u32),
    stopping: &dyn Fn() -> bool,
    pause: impl Fn(Duration) -> Woken,
) -> Result<(), NotDone> {
    let stopped = Cell::new(false);
    let opened = open_with_schedule(
        &OPEN_PAUSES,
        || {
            if stopped.get() || stopping() || Instant::now() >= write.until {
                Err(GIVEN_UP)
            } else if clipboard.owner_hung() {
                // It is told as the clipboard is emptied, and would hold it.
                Err(CLIPBOARD_HELD)
            } else {
                clipboard.open()
            }
        },
        |time| stopped.set(pause(time) == Woken::Stopped),
    );
    let failed = |failure| Err(NotDone::Failed(failure));
    match opened {
        Ok(()) => {}
        Err(CopyFailure::Busy) => return failed(WriteFailure::Busy),
        Err(CopyFailure::Failed(GIVEN_UP)) => return failed(WriteFailure::Late),
        Err(CopyFailure::Failed(code)) => return failed(WriteFailure::Refused(code)),
    }
    let _open = Opened(clipboard);
    // Only a look tells a new copy from the one picked over, rendered.
    if ![0, seen].contains(&clipboard.sequence()) {
        return Err(NotDone::Newer(write));
    }
    if clipboard.sequence() != picked_over {
        return failed(WriteFailure::Overtaken);
    }
    if let Err(code) = writer.empty() {
        return failed(WriteFailure::Refused(code));
    }
    if let Err(code) = write.parts.into_iter().try_for_each(|ready| writer.put(ready)) {
        if let Err(again) = writer.empty() {
            eprintln!("hexway: a part of a clipboard history item is left on the clipboard (error 0x{again:08X})");
        }
        return failed(WriteFailure::Emptied(code));
    }
    Ok(())
}
