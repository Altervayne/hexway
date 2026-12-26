//! Plain text on the clipboard: copying an answer and pasting into search.
//! Opening and emptying the clipboard can send messages to the program that
//! owns it, and reading a format it renders late sends one too, so both run
//! from `run_outside_handler`, never inside a handler call. Text can be marked
//! not to upload to the cloud clipboard, and the helpers that put bytes on the open clipboard
//! serve the image copy too (`capture::clipboard_image`). A file goes on it
//! as Explorer copies one: a file drop list, never the file's bytes.

// -- Std Imports --
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, IsClipboardFormatAvailable,
    OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::CF_HDROP;
use windows::Win32::UI::Shell::DROPFILES;
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::capture::{CopyFailure, open_with_retries};
use super::window::WindowHandle;
use super::{Error, most_recent_error_code};

/// `CF_UNICODETEXT`, defined locally: its binding lives behind the OLE
/// feature, which nothing else here needs.
const UNICODE_TEXT_FORMAT: u32 = 13;

/// The longest text a paste takes, in UTF-16 units. A clipboard holding a
/// whole document pastes its start into a one-line field.
const MAXIMUM_PASTE_UNITS: usize = 4096;

/// The clipboard's sequence number, which changes with each change of what
/// it holds: two equal readings mean nothing was copied between them.
pub fn clipboard_sequence() -> u32 {
    // SAFETY: reads a counter of the window station; no clipboard is opened.
    unsafe { GetClipboardSequenceNumber() }
}

/// Put `text` on the clipboard as Unicode text, owned by `owner`.
pub fn copy_text(owner: WindowHandle, text: &str) -> Result<(), Error> {
    copy_unicode(owner, text, false)
}

/// Put `text` on the clipboard as Unicode text, marked not to upload to
/// the cloud clipboard. For text read out of something the person captured;
/// a clipboard another program holds is tried again as an image copy is.
pub fn copy_text_local(owner: WindowHandle, text: &str) -> Result<(), CopyFailure> {
    open_with_retries(
        || {
            // SAFETY: opens the clipboard for this thread's window; closed in
            // `fill_open_clipboard`.
            unsafe { OpenClipboard(Some(owner.hwnd())) }.map_err(|_| most_recent_error_code())
        },
        std::thread::sleep,
    )?;
    fill_open_clipboard(text, true).map_err(|error| match error {
        Error::ClipboardFailed(code) => CopyFailure::Failed(code),
        _ => CopyFailure::Failed(0),
    })
}

/// Put the file at `path` on the clipboard, owned by `owner`, as a file drop
/// list: a paste in Explorer or a chat copies the file itself. A clipboard
/// another program holds is tried again as an image copy is.
pub fn copy_file(owner: WindowHandle, path: &Path) -> Result<(), CopyFailure> {
    open_with_retries(
        || {
            // SAFETY: opens the clipboard for this thread's window; closed
            // below on every path.
            unsafe { OpenClipboard(Some(owner.hwnd())) }.map_err(|_| most_recent_error_code())
        },
        std::thread::sleep,
    )?;
    let drop_list = file_drop_list(path);
    // SAFETY: the clipboard is open on this thread and closed on every path
    // below.
    let result = unsafe {
        let result = EmptyClipboard()
            .map_err(|_| Error::ClipboardFailed(most_recent_error_code()))
            .and_then(|()| put_bytes(u32::from(CF_HDROP.0), &drop_list));
        let _ = CloseClipboard();
        result
    };
    result.map_err(|error| match error {
        Error::ClipboardFailed(code) => CopyFailure::Failed(code),
        _ => CopyFailure::Failed(0),
    })
}

/// A file drop list of one path: the `DROPFILES` header, saying wide
/// characters follow it, then the path, its NUL, and the NUL ending the list.
fn file_drop_list(path: &Path) -> Vec<u8> {
    let header = size_of::<DROPFILES>() as u32;
    // The list's offset, the drop point (x, y), whether that point is in a
    // non-client area, and whether the names are wide.
    let mut bytes: Vec<u8> = [header, 0, 0, 0, 1].into_iter().flat_map(u32::to_le_bytes).collect();
    let units = path.as_os_str().encode_wide().chain([0, 0]);
    bytes.extend(units.flat_map(u16::to_le_bytes));
    bytes
}

fn copy_unicode(owner: WindowHandle, text: &str, local_only: bool) -> Result<(), Error> {
    // SAFETY: the clipboard is opened for this thread's window, and closed by
    // `fill_open_clipboard`.
    unsafe { OpenClipboard(Some(owner.hwnd())) }.map_err(|_| Error::ClipboardFailed(most_recent_error_code()))?;
    fill_open_clipboard(text, local_only)
}

/// Empty the clipboard this thread opened, put `text` on it, and close it.
fn fill_open_clipboard(text: &str, local_only: bool) -> Result<(), Error> {
    let bytes: Vec<u8> = text.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect();
    // SAFETY: the clipboard is open on this thread and closed on every path
    // below.
    unsafe {
        let result = EmptyClipboard()
            .map_err(|_| Error::ClipboardFailed(most_recent_error_code()))
            .and_then(|()| put_bytes(UNICODE_TEXT_FORMAT, &bytes))
            .and_then(|()| if local_only { keep_local() } else { Ok(()) });
        let _ = CloseClipboard();
        result
    }
}

/// A block of memory the clipboard can take, freed here unless it does.
pub(super) struct ClipboardBlock(HGLOBAL);

impl ClipboardBlock {
    /// A block holding `bytes`, made whether or not the clipboard is open.
    pub(super) fn holding(bytes: &[u8]) -> Result<ClipboardBlock, Error> {
        let failed = || Error::ClipboardFailed(most_recent_error_code());
        // SAFETY: the block is at least as long as `bytes`, is filled while
        // locked, and is freed by `drop` when it cannot be locked.
        unsafe {
            let block = ClipboardBlock(GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(|_| failed())?);
            let destination = GlobalLock(block.0) as *mut u8;
            if destination.is_null() {
                return Err(failed());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), destination, bytes.len());
            let _ = GlobalUnlock(block.0);
            Ok(block)
        }
    }

    /// Hand the block to the open clipboard as `format`.
    pub(super) fn put(self, format: u32) -> Result<(), Error> {
        // SAFETY: a block of this value's own. After a successful call the
        // system owns it, so it is not freed here; without an open clipboard
        // the call fails and nothing is handed over.
        if unsafe { SetClipboardData(format, Some(HANDLE(self.0.0))) }.is_err() {
            return Err(Error::ClipboardFailed(most_recent_error_code()));
        }
        std::mem::forget(self);
        Ok(())
    }
}

impl Drop for ClipboardBlock {
    fn drop(&mut self) {
        // SAFETY: made by `holding` and never handed over: `put` forgets the
        // value once it is.
        let _ = unsafe { GlobalFree(Some(self.0)) };
    }
}

/// Hand `bytes` to the open clipboard as `format`, in a block the system
/// owns after a successful call.
pub(super) fn put_bytes(format: u32, bytes: &[u8]) -> Result<(), Error> {
    ClipboardBlock::holding(bytes)?.put(format)
}

/// The formats that keep a copy off the cloud clipboard and out of the
/// clipboard history, each a DWORD of 0.
pub(super) const CLOUD_UPLOAD: PCWSTR = w!("CanUploadToCloudClipboard");
pub(super) const HISTORY_ALLOWED: PCWSTR = w!("CanIncludeInClipboardHistory");

/// On the open clipboard, ask Windows not to upload the content to the cloud
/// clipboard: the `CanUploadToCloudClipboard` format, a DWORD of 0. Local
/// clipboard history is not affected.
pub(super) fn keep_local() -> Result<(), Error> {
    // SAFETY: registers a format by a null-terminated name that outlives the
    // call.
    let format = unsafe { RegisterClipboardFormatW(CLOUD_UPLOAD) };
    if format == 0 {
        return Err(Error::ClipboardFailed(most_recent_error_code()));
    }
    put_bytes(format, &0u32.to_le_bytes())
}

/// On the open clipboard, ask Windows to keep the content out of the
/// clipboard history (Win+V): the `CanIncludeInClipboardHistory` format, a
/// DWORD of 0.
pub(super) fn keep_out_of_history() -> Result<(), Error> {
    // SAFETY: registers a format by a null-terminated name that outlives the
    // call.
    let format = unsafe { RegisterClipboardFormatW(HISTORY_ALLOWED) };
    if format == 0 {
        return Err(Error::ClipboardFailed(most_recent_error_code()));
    }
    put_bytes(format, &0u32.to_le_bytes())
}

/// The clipboard's text, or `None` when it holds none or only spaces. The
/// field it lands in makes it one line.
pub fn paste_text(owner: WindowHandle) -> Option<String> {
    // SAFETY: the clipboard is opened for this thread's window and closed on
    // every path. The data handle is only read while locked, and never freed:
    // the clipboard owns it. The read stops at the first NUL or at the cap.
    unsafe {
        IsClipboardFormatAvailable(UNICODE_TEXT_FORMAT).ok()?;
        OpenClipboard(Some(owner.hwnd())).ok()?;
        let text = (|| {
            let handle = GetClipboardData(UNICODE_TEXT_FORMAT).ok()?;
            let block = HGLOBAL(handle.0);
            let source = GlobalLock(block) as *const u16;
            if source.is_null() {
                return None;
            }
            let limit = (GlobalSize(block) / size_of::<u16>()).min(MAXIMUM_PASTE_UNITS);
            let mut length = 0;
            while length < limit && *source.add(length) != 0 {
                length += 1;
            }
            let units = std::slice::from_raw_parts(source, length).to_vec();
            let _ = GlobalUnlock(block);
            Some(String::from_utf16_lossy(&units))
        })();
        let _ = CloseClipboard();
        text.filter(|text| !text.trim().is_empty())
    }
}

/// What a paste of files found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PastedFiles {
    /// The clipboard's file drop list, as its bytes.
    List(Vec<u8>),
    /// Anything but files, or nothing.
    NoFiles,
    /// The clipboard or its list could not be read.
    Unread,
}

/// The files on the clipboard. Nothing else on it is read. A clipboard another
/// program holds is tried again as a copy is.
pub fn paste_files(owner: WindowHandle) -> PastedFiles {
    let format = u32::from(CF_HDROP.0);
    // SAFETY: asks whether the clipboard offers a format; nothing is opened.
    if unsafe { IsClipboardFormatAvailable(format) }.is_err() {
        return PastedFiles::NoFiles;
    }
    let opened = open_with_retries(
        || {
            // SAFETY: opens the clipboard for this thread's window; closed
            // below on every path.
            unsafe { OpenClipboard(Some(owner.hwnd())) }.map_err(|_| most_recent_error_code())
        },
        std::thread::sleep,
    );
    if opened.is_err() {
        return PastedFiles::Unread;
    }
    // SAFETY: the clipboard is open on this thread and closed before the
    // return. The block is the clipboard's own: read while locked, up to the
    // size it has, and never freed.
    unsafe {
        let bytes = GetClipboardData(format).ok().and_then(|handle| {
            let block = HGLOBAL(handle.0);
            let source = GlobalLock(block) as *const u8;
            if source.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(source, GlobalSize(block)).to_vec();
            let _ = GlobalUnlock(block);
            Some(bytes)
        });
        let _ = CloseClipboard();
        bytes.map_or(PastedFiles::Unread, PastedFiles::List)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::file_drop_list;
    use std::path::Path;

    #[test]
    fn a_file_drop_list_is_the_header_then_the_wide_path_ending_in_two_nuls() {
        let bytes = file_drop_list(Path::new(r"C:\V\a.mp4"));
        assert_eq!(&bytes[..4], &20u32.to_le_bytes(), "the list follows the 20-byte header");
        assert_eq!(&bytes[16..20], &1u32.to_le_bytes(), "wide names");
        assert!(bytes[4..16].iter().all(|byte| *byte == 0), "no drop point");
        let units: Vec<u16> = bytes[20..].chunks(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
        let mut expected: Vec<u16> = r"C:\V\a.mp4".encode_utf16().collect();
        expected.extend([0, 0]);
        assert_eq!(units, expected);
    }
}
