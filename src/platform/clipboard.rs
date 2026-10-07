//! Plain text on the clipboard: copying an answer and pasting into search.
//! Opening and emptying the clipboard can send messages to the program that
//! owns it, and reading a format it renders late sends one too, so both run
//! from `run_outside_handler`, never inside a handler call.

// -- Windows Imports --
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};

// -- Crate Imports --
use super::window::WindowHandle;
use super::{Error, most_recent_error_code};

/// `CF_UNICODETEXT`, defined locally: its binding lives behind the OLE
/// feature, which nothing else here needs.
const UNICODE_TEXT_FORMAT: u32 = 13;

/// The longest text a paste takes, in UTF-16 units. A clipboard holding a
/// whole document pastes its start into a one-line field.
const MAXIMUM_PASTE_UNITS: usize = 4096;

/// Put `text` on the clipboard as Unicode text, owned by `owner`.
pub fn copy_text(owner: WindowHandle, text: &str) -> Result<(), Error> {
    let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let failed = || Error::ClipboardFailed(most_recent_error_code());
    // SAFETY: the clipboard is opened for this thread's window and closed on
    // every path below. The block is filled while locked and unlocked before it
    // is handed over; after a successful `SetClipboardData` the system owns it,
    // and on failure it is freed here.
    unsafe {
        OpenClipboard(Some(owner.hwnd())).map_err(|_| failed())?;
        let result = (|| {
            EmptyClipboard().map_err(|_| failed())?;
            let block: HGLOBAL =
                GlobalAlloc(GMEM_MOVEABLE, units.len() * size_of::<u16>()).map_err(|_| failed())?;
            let destination = GlobalLock(block) as *mut u16;
            if destination.is_null() {
                let _ = GlobalFree(Some(block));
                return Err(failed());
            }
            std::ptr::copy_nonoverlapping(units.as_ptr(), destination, units.len());
            let _ = GlobalUnlock(block);
            if SetClipboardData(UNICODE_TEXT_FORMAT, Some(HANDLE(block.0))).is_err() {
                let _ = GlobalFree(Some(block));
                return Err(failed());
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        result
    }
}

/// The clipboard's text, or `None` when it holds none. Only the first line is
/// kept, trimmed, since it lands in a one-line field.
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
        let first_line = text?.lines().next().unwrap_or_default().trim().to_owned();
        (!first_line.is_empty()).then_some(first_line)
    }
}
