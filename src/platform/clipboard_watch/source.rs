//! The clipboard as the watch uses it. `ClipboardSource` is every call the
//! watch makes on it, so its order can be tested away from the real one;
//! `WindowsClipboard` makes them for the watch's window. Only `open` to
//! `close` keeps the clipboard from other programs, and in between a read
//! waits on the program whose copy it is.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, CountClipboardFormats, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{CF_DIB, CF_DIBV5, CF_HDROP, CF_UNICODETEXT};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::owner::{Owner, clipboard_owner, clipboard_owner_hung, front_program, in_remote_session, window_answers};
use crate::platform::clipboard::clipboard_sequence;
use crate::platform::clipboard::reach::{HISTORY_ALLOWED, MONITORS_EXCLUDED};
use crate::platform::most_recent_error_code;

/// The formats the history reads. Every one is a block of memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardFormat {
    /// UTF-16.
    Text,
    Html,
    Rtf,
    Png,
    DibV5,
    Dib,
    /// A `DROPFILES` block of paths.
    Files,
}

/// The formats a program adds to say who may keep its copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Marker {
    MonitorsExcluded,
    ViewersIgnored,
    /// Holds a number: zero keeps the copy out of a history.
    HistoryAllowed,
}

/// What came of reading one format.
pub(super) enum Taken {
    Bytes(Vec<u8>),
    /// How many bytes it has.
    TooLarge(usize),
    Unreadable,
}

/// The calls the watch makes on the clipboard.
pub(super) trait ClipboardSource {
    /// The number that changes with what the clipboard holds; zero when it
    /// cannot be read.
    fn sequence(&self) -> u32;
    fn offers(&self, format: ClipboardFormat) -> bool;
    fn carries(&self, marker: Marker) -> bool;
    fn owner(&self) -> Option<Owner>;
    /// Whether the program owning the clipboard is not responding, and would
    /// hold a read for as long as Windows waits.
    fn owner_hung(&self) -> bool;
    /// Whether the window of `owner` is still there and handles a message
    /// soon, which one that is closing does not.
    fn window_answers(&self, owner: &Owner) -> bool;
    /// How many formats the clipboard lists, the ones Windows derives from
    /// others included.
    fn listed(&self) -> u32;
    /// The time, from any fixed moment.
    fn clock(&self) -> Duration;
    /// The full path of the program in front.
    fn front(&self) -> Option<String>;
    fn remote_session(&self) -> bool;
    /// Open the clipboard, or give the Windows error code.
    fn open(&self) -> Result<(), u32>;
    fn close(&self);
    /// The number an open clipboard holds for `marker`.
    fn marker_value(&self, marker: Marker) -> Option<u32>;
    /// Copy `format` off the open clipboard when it is at most `most` bytes.
    fn read(&self, format: ClipboardFormat, most: usize) -> Taken;
}

/// The clipboard held open, closed when this drops.
pub(super) struct Opened<'a>(pub(super) &'a dyn ClipboardSource);

impl Drop for Opened<'_> {
    fn drop(&mut self) {
        self.0.close();
    }
}

// ######################
// # The real clipboard #
// ######################

/// The real clipboard, opened for the watch's window.
pub(super) struct WindowsClipboard {
    window: HWND,
    made: Instant,
    html: u32,
    rtf: u32,
    png: u32,
    monitors_excluded: u32,
    viewers_ignored: u32,
    history_allowed: u32,
}

impl WindowsClipboard {
    /// The clipboard for `window`, a window of this thread. A format Windows
    /// will not name fails it: a marker without a number would go unseen.
    pub(super) fn new(window: HWND) -> Result<WindowsClipboard, u32> {
        Ok(WindowsClipboard {
            window,
            made: Instant::now(),
            html: registered(w!("HTML Format"))?,
            rtf: registered(w!("Rich Text Format"))?,
            png: registered(w!("PNG"))?,
            monitors_excluded: registered(MONITORS_EXCLUDED)?,
            viewers_ignored: registered(w!("Clipboard Viewer Ignore"))?,
            history_allowed: registered(HISTORY_ALLOWED)?,
        })
    }

    pub(super) fn number_of(&self, format: ClipboardFormat) -> u32 {
        match format {
            ClipboardFormat::Text => u32::from(CF_UNICODETEXT.0),
            ClipboardFormat::Html => self.html,
            ClipboardFormat::Rtf => self.rtf,
            ClipboardFormat::Png => self.png,
            ClipboardFormat::DibV5 => u32::from(CF_DIBV5.0),
            ClipboardFormat::Dib => u32::from(CF_DIB.0),
            ClipboardFormat::Files => u32::from(CF_HDROP.0),
        }
    }

    fn marker_number(&self, marker: Marker) -> u32 {
        match marker {
            Marker::MonitorsExcluded => self.monitors_excluded,
            Marker::ViewersIgnored => self.viewers_ignored,
            Marker::HistoryAllowed => self.history_allowed,
        }
    }
}

impl ClipboardSource for WindowsClipboard {
    fn sequence(&self) -> u32 {
        clipboard_sequence()
    }

    fn offers(&self, format: ClipboardFormat) -> bool {
        is_offered(self.number_of(format))
    }

    fn carries(&self, marker: Marker) -> bool {
        is_offered(self.marker_number(marker))
    }

    fn owner(&self) -> Option<Owner> {
        clipboard_owner()
    }

    fn owner_hung(&self) -> bool {
        clipboard_owner_hung()
    }

    fn window_answers(&self, owner: &Owner) -> bool {
        window_answers(owner)
    }

    fn listed(&self) -> u32 {
        // SAFETY: takes nothing and opens nothing.
        unsafe { CountClipboardFormats() }.max(0) as u32
    }

    fn clock(&self) -> Duration {
        self.made.elapsed()
    }

    fn front(&self) -> Option<String> {
        front_program()
    }

    fn remote_session(&self) -> bool {
        in_remote_session()
    }

    fn open(&self) -> Result<(), u32> {
        // SAFETY: opens the clipboard for this thread's own window; `Opened`
        // closes it.
        unsafe { OpenClipboard(Some(self.window)) }.map_err(|_| most_recent_error_code())
    }

    fn close(&self) {
        // SAFETY: closes the clipboard this thread opened; without an open one
        // the call only fails.
        let _ = unsafe { CloseClipboard() };
    }

    fn marker_value(&self, marker: Marker) -> Option<u32> {
        with_block(self.marker_number(marker), |bytes| bytes.first_chunk().copied().map(u32::from_le_bytes))?
    }

    fn read(&self, format: ClipboardFormat, most: usize) -> Taken {
        with_block(self.number_of(format), |block| taken(format, block, most)).unwrap_or(Taken::Unreadable)
    }
}

/// The number of the format named `name`.
pub(super) fn registered(name: PCWSTR) -> Result<u32, u32> {
    // SAFETY: `name` is a null-terminated literal that outlives the call.
    match unsafe { RegisterClipboardFormatW(name) } {
        0 => Err(most_recent_error_code()),
        number => Ok(number),
    }
}

pub(super) fn is_offered(number: u32) -> bool {
    // SAFETY: asks whether a format is there, by its number; nothing is
    // opened, rendered or read.
    unsafe { IsClipboardFormatAvailable(number) }.is_ok()
}

/// A block of the clipboard's, unlocked when this drops.
struct LockedBlock(HGLOBAL);

impl Drop for LockedBlock {
    fn drop(&mut self) {
        // SAFETY: undoes the one `GlobalLock` that made this value. The block
        // is the clipboard's and is never freed here.
        let _ = unsafe { GlobalUnlock(self.0) };
    }
}

/// Lend `take` the bytes of format `number` of the open clipboard; `None`
/// when they are not there, empty or not rendered.
pub(super) fn with_block<T>(number: u32, take: impl FnOnce(&[u8]) -> T) -> Option<T> {
    // SAFETY: takes a number and gives a handle the clipboard owns; without
    // an open clipboard the call fails.
    let block = HGLOBAL(unsafe { GetClipboardData(number) }.ok()?.0);
    // SAFETY: every format asked for is a global memory block, valid while the
    // clipboard stays open, which it does for the whole of this function. A
    // handle that is no such block gives a size of zero.
    let size = unsafe { GlobalSize(block) };
    if size == 0 {
        return None;
    }
    // SAFETY: as above; the lock is undone by `LockedBlock`.
    let start = unsafe { GlobalLock(block) } as *const u8;
    if start.is_null() {
        return None;
    }
    let _locked = LockedBlock(block);
    // SAFETY: a locked block is `size` readable bytes from `start`, and stays
    // in place until `_locked` drops, after `take` returned. This process's
    // copy of it is written by nobody while the clipboard is open here, and
    // the borrow cannot leave `take`.
    Some(take(unsafe { std::slice::from_raw_parts(start, size) }))
}

/// The part of a block its program wrote: text and markup end at a NUL, and
/// what follows it is whatever the memory held before.
fn content_of(format: ClipboardFormat, bytes: &[u8]) -> &[u8] {
    let end = match format {
        ClipboardFormat::Text => {
            let units = bytes.chunks_exact(2);
            Some(units.clone().position(|unit| unit == [0, 0]).unwrap_or(units.len()) * 2)
        }
        ClipboardFormat::Html | ClipboardFormat::Rtf => bytes.iter().position(|byte| *byte == 0),
        ClipboardFormat::Png | ClipboardFormat::DibV5 | ClipboardFormat::Dib | ClipboardFormat::Files => None,
    };
    &bytes[..end.unwrap_or(bytes.len())]
}

/// The content of `block` in memory of Hexway's own, when it is at most `most`
/// bytes. The content is measured, not the block, which can be far longer.
/// Memory that runs out loses the format, not the process.
fn taken(format: ClipboardFormat, block: &[u8], most: usize) -> Taken {
    let content = content_of(format, block);
    if content.len() > most {
        return Taken::TooLarge(content.len());
    }
    let mut copy = Vec::new();
    if copy.try_reserve_exact(content.len()).is_err() {
        return Taken::Unreadable;
    }
    copy.extend_from_slice(content);
    Taken::Bytes(copy)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ClipboardFormat, Taken, content_of, taken};

    #[test]
    fn text_and_markup_end_at_their_nul_and_other_blocks_are_whole() {
        assert_eq!(content_of(ClipboardFormat::Text, b"a\0b\0\0\0z\0"), b"a\0b\0");
        assert_eq!(content_of(ClipboardFormat::Text, b"\x00\x01\x01\x00"), b"\x00\x01\x01\x00", "two halves are no NUL");
        assert_eq!(content_of(ClipboardFormat::Text, b"a\0b\0c"), b"a\0b\0", "a stray last byte");
        assert_eq!(content_of(ClipboardFormat::Text, b"\0\0"), b"");
        for markup in [ClipboardFormat::Html, ClipboardFormat::Rtf] {
            assert_eq!(content_of(markup, b"<b>\0zz"), b"<b>");
            assert_eq!(content_of(markup, b"<b>"), b"<b>");
        }
        for block in [ClipboardFormat::Png, ClipboardFormat::DibV5, ClipboardFormat::Dib, ClipboardFormat::Files] {
            assert_eq!(content_of(block, b"a\0b"), b"a\0b");
        }
    }

    #[test]
    fn the_limit_measures_the_content_and_not_the_block_around_it() {
        let read = |format, block: &[u8], most| match taken(format, block, most) {
            Taken::Bytes(bytes) => Some(bytes),
            _ => None,
        };
        let mut roomy = b"a\0b\0".to_vec();
        roomy.resize(4096, 0);
        assert_eq!(read(ClipboardFormat::Text, &roomy, 4).as_deref(), Some(b"a\0b\0".as_slice()));
        assert_eq!(read(ClipboardFormat::Text, &roomy, 3), None);
        assert_eq!(read(ClipboardFormat::Html, &roomy, 1).as_deref(), Some(b"a".as_slice()));
        assert_eq!(read(ClipboardFormat::Png, &roomy, 4095), None, "a block of its own size");
        assert_eq!(read(ClipboardFormat::Png, &roomy, 4096).map(|bytes| bytes.len()), Some(4096));
    }
}
