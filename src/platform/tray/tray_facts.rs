//! What the tray asks the system about the apps that message it: which
//! process owns a window and when that process started, whether a process
//! runs the program a message names (a known folder written as its GUID
//! resolved first), and the tray's own copy of an icon handle, made before
//! the app is answered since the app may destroy its own at once. A handle
//! from another process arrives as a 32-bit value and is sign-extended.

// -- Std Imports --
use std::cell::RefCell;

// -- Windows Imports --
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{KNOWN_FOLDER_FLAG, SHGetKnownFolderPath};
use windows::Win32::UI::WindowsAndMessaging::{CopyIcon, DestroyIcon, HICON};
use windows::core::GUID;

// -- Crate Imports --
use crate::config::parse_guid;
use crate::platform::ImagePixels;
use crate::platform::foreign::{icon_pixels, process_facts, process_start, window_process};
use crate::tray::{ProcessStamp, SenderPath, TrayFacts, same_program};

pub(super) use crate::tray::handle_bits;

/// The system's answers, read on the tray thread for one message or one
/// look, each process's start read once.
#[derive(Default)]
pub(super) struct SystemFacts {
    starts: RefCell<Vec<(u32, u64)>>,
    /// The window the message came with, as its sender gave it; zero when none.
    sender_window: u32,
}

impl SystemFacts {
    /// The facts for one message that came with the window `sender_window`.
    pub(super) fn with_sender(sender_window: usize) -> SystemFacts {
        SystemFacts { sender_window: sender_window as u32, ..SystemFacts::default() }
    }
}

impl TrayFacts for SystemFacts {
    fn owner_of(&self, window: u32) -> Option<ProcessStamp> {
        let id = window_process(handle_bits(window))?;
        let known = self.starts.borrow().iter().find(|(held, _)| *held == id).map(|(_, started)| *started);
        let started = known.unwrap_or_else(|| {
            let started = process_start(id);
            self.starts.borrow_mut().push((id, started));
            started
        });
        Some(ProcessStamp { id, started })
    }

    fn runs_program(&self, process: ProcessStamp, program: &SenderPath) -> bool {
        let facts = process_facts(process.id);
        facts.start_time == process.started && same_program(&facts.image_path, program.as_str(), &known_folder_path)
    }

    fn sender(&self) -> Option<u32> {
        (self.sender_window != 0).then(|| window_process(handle_bits(self.sender_window))).flatten()
    }
}

/// The folder a known folder's GUID in braces names, when Windows knows it.
pub(super) fn known_folder_path(braced: &str) -> Option<String> {
    let bytes = parse_guid(braced)?.to_le_bytes();
    let guid = GUID {
        data1: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        data2: u16::from_le_bytes([bytes[4], bytes[5]]),
        data3: u16::from_le_bytes([bytes[6], bytes[7]]),
        data4: [bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]],
    };
    // SAFETY: a GUID that outlives the call; the path it returns is freed
    // below on every path.
    let path = unsafe { SHGetKnownFolderPath(&guid, KNOWN_FOLDER_FLAG(0), None) }.ok()?;
    // SAFETY: a NUL-terminated string the shell allocated, read then freed.
    unsafe {
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as *const core::ffi::c_void));
        text
    }
}

/// `sent`, a program path as a sender wrote it, with a leading known folder
/// written as its GUID resolved; as written when Windows does not know it.
pub(crate) fn resolved_program(sent: &str) -> String {
    let Some((folder, rest)) = sent.strip_prefix('{').and_then(|rest| rest.split_once('}')) else {
        return sent.to_owned();
    };
    match known_folder_path(&format!("{{{folder}}}")) {
        Some(root) => format!("{root}{rest}"),
        None => sent.to_owned(),
    }
}

/// The tray's own copy of an app's icon, destroyed when the last holder
/// lets it go. It crosses threads as integer bits, as a worker's poster does.
pub(crate) struct TrayIconCopy {
    bits: isize,
}

impl TrayIconCopy {
    /// Copy the icon whose 32-bit handle value an app sent, or `None` when it
    /// is no icon this process can read.
    pub(super) fn copy_of(value: u32) -> Option<TrayIconCopy> {
        let icon = HICON(handle_bits(value) as *mut core::ffi::c_void);
        // SAFETY: copies an icon handle the system checks; a stale or foreign
        // non-icon value fails the copy.
        let copy = unsafe { CopyIcon(icon) }.ok()?;
        Some(TrayIconCopy { bits: copy.0 as isize })
    }

    /// A copy of no icon, for tests of the layers above.
    #[cfg(test)]
    pub(crate) fn for_test() -> TrayIconCopy {
        TrayIconCopy { bits: 0 }
    }

    /// The copy's own handle value, as another process may be handed it.
    pub(super) fn bits(&self) -> isize {
        self.bits
    }

    /// The icon at `side` pixels square, premultiplied. Called on the imagery
    /// worker.
    pub(crate) fn pixels(&self, side: u32) -> Option<ImagePixels> {
        icon_pixels(HICON(self.bits as *mut core::ffi::c_void), side)
    }
}

impl Drop for TrayIconCopy {
    fn drop(&mut self) {
        // SAFETY: destroys the copy this value made, once.
        unsafe {
            let _ = DestroyIcon(HICON(self.bits as *mut core::ffi::c_void));
        }
    }
}

impl std::fmt::Debug for TrayIconCopy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("TrayIconCopy")
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{handle_bits, known_folder_path};

    #[test]
    fn a_handle_value_is_sign_extended() {
        assert_eq!(handle_bits(0x0004_0A2C), 0x0004_0A2C);
        assert_eq!(handle_bits(0xFFFF_FFF0), -16);
    }

    #[test]
    fn the_windows_folder_resolves_and_text_that_is_no_guid_does_not() {
        let windows = known_folder_path("{F38BF404-1D43-42F2-9305-67DE0B28FC23}").expect("the Windows folder");
        assert!(windows.to_ascii_lowercase().ends_with("windows"), "{windows}");
        assert_eq!(known_folder_path("{not a guid}"), None);
    }
}
