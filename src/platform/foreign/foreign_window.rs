//! `ForeignWindow`: the opaque token for another process's top-level window,
//! and the reads of it that never send a message to it, so the UI thread can
//! make them while that window's thread is hung. A token carries the process
//! id read when the window was first seen, and every act on it checks that the
//! handle is still a window of that process first: handles are recycled, and a
//! stale token must never act on an unrelated window.

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_OWNER, GetClassNameW, GetWindow, GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow, IsIconic,
    IsWindow, IsZoomed,
};
use windows::core::PWSTR;

// ##################
// # Foreign window #
// ##################

/// Another process's window: its handle's bits and the process that owned it
/// when it was seen. `Send`, so it crosses to a worker; only `platform` turns
/// it back into a handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ForeignWindow {
    bits: isize,
    process_id: u32,
}

impl ForeignWindow {
    /// The token for `window` as it is now, or `None` when it is not a window
    /// or its process cannot be read.
    pub(in crate::platform) fn from_handle(window: HWND) -> Option<ForeignWindow> {
        let process_id = process_of(window)?;
        Some(ForeignWindow {
            bits: window.0 as isize,
            process_id,
        })
    }

    pub(in crate::platform) fn handle(self) -> HWND {
        HWND(self.bits as *mut core::ffi::c_void)
    }

    /// A token for tests of the layers above, naming no real window.
    #[cfg(test)]
    pub fn for_test(bits: isize, process_id: u32) -> ForeignWindow {
        ForeignWindow { bits, process_id }
    }

    /// The process that owned the window when it was seen.
    pub fn process_id(self) -> u32 {
        self.process_id
    }

    /// The handle's bits, for keys and ordering only.
    pub fn bits(self) -> isize {
        self.bits
    }

    /// Whether the handle is still a window of the process it was seen in.
    /// Every act on the window checks this first.
    pub fn is_alive(self) -> bool {
        // SAFETY: `IsWindow` takes any value and only answers whether it names
        // a window now.
        let is_window = unsafe { IsWindow(Some(self.handle())) }.as_bool();
        is_window && process_of(self.handle()) == Some(self.process_id)
    }

    /// The window's caption. Reads the caption stored for another process's
    /// window without sending it anything; at most 511 characters, each
    /// control character a space.
    pub fn title(self) -> String {
        let mut buffer = [0u16; 512];
        // SAFETY: the buffer outlives the call, which writes within its length.
        let length = unsafe { GetWindowTextW(self.handle(), &mut buffer) };
        printable(&String::from_utf16_lossy(&buffer[..length.max(0) as usize]))
    }

    /// The window's class name.
    pub fn class_name(self) -> String {
        class_of(self.handle())
    }

    /// The window's state flags, read without sending it anything.
    pub fn flags(self) -> WindowFlags {
        let window = self.handle();
        // SAFETY: each is a read of the window's own state on any handle.
        unsafe {
            WindowFlags {
                minimized: IsIconic(window).as_bool(),
                maximized: IsZoomed(window).as_bool(),
                hung: IsHungAppWindow(window).as_bool(),
            }
        }
    }
}

impl crate::platform::WindowHandle {
    /// One of Hexway's own windows as a window focus can go back to.
    pub fn as_foreign(self) -> Option<ForeignWindow> {
        ForeignWindow::from_handle(self.hwnd())
    }
}

/// What a window is doing now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowFlags {
    pub minimized: bool,
    pub maximized: bool,
    /// Windows calls it not responding.
    pub hung: bool,
}

/// The process owning the window with handle bits `bits`, or `None` when they
/// name no window. A local read; nothing is sent to the window.
pub fn window_process(bits: isize) -> Option<u32> {
    process_of(HWND(bits as *mut core::ffi::c_void))
}

/// Who owns a window: its process and when that process started, so a
/// handle or a process id used again later names someone else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowOwner {
    pub process_id: u32,
    /// In 100 ns ticks since 1601; zero when it cannot be read.
    pub process_start: u64,
}

/// The token for the window with handle bits `bits`, any window of any
/// process, or `None` when they name none.
pub fn foreign_window(bits: isize) -> Option<ForeignWindow> {
    ForeignWindow::from_handle(HWND(bits as *mut core::ffi::c_void))
}

/// Whether the window with handle bits `bits` has an owner window: an app's
/// dialog. A local read; nothing is sent to the window.
pub fn has_owner_window(bits: isize) -> bool {
    // SAFETY: `GetWindow` takes any value and reads the window's owner.
    unsafe { GetWindow(HWND(bits as *mut core::ffi::c_void), GW_OWNER) }.is_ok_and(|owner| !owner.0.is_null())
}

/// The owner of the window with handle bits `bits`, or `None` when they name
/// no window, hidden or not. Local reads; nothing is sent to the window.
pub fn window_owner(bits: isize) -> Option<WindowOwner> {
    let process_id = window_process(bits)?;
    Some(WindowOwner {
        process_id,
        process_start: process_start(process_id),
    })
}

/// The process owning `window`, or `None` when it names no window.
pub(in crate::platform) fn process_of(window: HWND) -> Option<u32> {
    let mut process_id = 0u32;
    // SAFETY: writes the owning process id into the local; a handle that is no
    // window yields thread id zero.
    let thread = unsafe { GetWindowThreadProcessId(window, Some(&mut process_id)) };
    (thread != 0 && process_id != 0).then_some(process_id)
}

/// The class name of `window`, empty when it names no window. A local read;
/// nothing is sent to the window. `GetClassNameW` cuts a name too long for
/// the buffer short silently, so the buffer is sized for the longest one.
pub(in crate::platform) fn class_of(window: HWND) -> String {
    let mut buffer = [0u16; 256];
    // SAFETY: the buffer outlives the call, which writes within its length.
    let length = unsafe { GetClassNameW(window, &mut buffer) };
    String::from_utf16_lossy(&buffer[..length.max(0) as usize])
}

/// Whether DWM cloaks `window`.
pub(in crate::platform) fn is_cloaked(window: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: reads a 4-byte attribute into the local of that size.
    let read = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut core::ffi::c_void,
            size_of::<u32>() as u32,
        )
    };
    read.is_ok() && cloaked != 0
}

// ###########
// # Process #
// ###########

/// What a process is, read through a limited query handle, which opens even
/// an elevated process.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProcessFacts {
    /// The full image path as Windows reports it, or empty when it cannot be
    /// read.
    pub image_path: String,
    /// When the process started, in 100 ns ticks since 1601; zero when unknown.
    pub start_time: u64,
}

/// The image path and start time of `process_id`.
pub fn process_facts(process_id: u32) -> ProcessFacts {
    // SAFETY: opens a query-only handle, closed below on every path.
    let Ok(process) =
        (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) })
    else {
        return ProcessFacts::default();
    };
    let mut buffer = vec![0u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: the buffer and its length outlive the call.
    let mut named = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        )
    };
    if named.is_err() {
        buffer = vec![0u16; 32767];
        length = buffer.len() as u32;
        // SAFETY: as above, with the longest path Windows writes.
        named = unsafe {
            QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut length,
            )
        };
    }
    let image_path = if named.is_ok() {
        String::from_utf16_lossy(&buffer[..length as usize])
    } else {
        String::new()
    };
    let start_time = start_of(process);
    // SAFETY: the handle opened above, closed once.
    let _ = unsafe { CloseHandle(process) };
    ProcessFacts {
        image_path,
        start_time,
    }
}

/// Whether `programs` lists the program at `image_path`. An entry is a full
/// path or a file name, lower-cased; the path is read ignoring ASCII case.
pub(in crate::platform) fn is_listed_program(programs: &[String], image_path: &str) -> bool {
    let full = image_path.to_ascii_lowercase();
    let name = full.rsplit(['\\', '/']).next().unwrap_or(full.as_str());
    programs.iter().any(|entry| *entry == full || *entry == name)
}

/// When `process_id` started, zero when it cannot be read.
pub(in crate::platform) fn process_start(process_id: u32) -> u64 {
    // SAFETY: opens a query-only handle, closed below.
    let Ok(process) =
        (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) })
    else {
        return 0;
    };
    let start = start_of(process);
    // SAFETY: the handle opened above, closed once.
    let _ = unsafe { CloseHandle(process) };
    start
}

/// When the open `process` started, zero when it cannot be read.
fn start_of(process: HANDLE) -> u64 {
    let (mut created, mut exited, mut kernel, mut user) = Default::default();
    // SAFETY: four times written into locals, on a handle the caller holds open.
    let timed = unsafe { GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) };
    if timed.is_ok() { ticks(created) } else { 0 }
}

fn ticks(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

/// `raw` with each control character a space: another process's caption can
/// hold line breaks, tabs or escapes, and a button draws one line.
fn printable(raw: &str) -> String {
    raw.chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{ForeignWindow, is_listed_program, printable, window_owner};
    use windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow;

    #[test]
    fn a_caption_never_carries_a_control_character() {
        assert_eq!(
            printable("Report\r\nfinal\t\u{1b}[31m"),
            "Report  final  [31m"
        );
        assert_eq!(printable("Plain title"), "Plain title");
    }

    #[test]
    fn a_token_with_another_process_id_is_never_alive() {
        // SAFETY: returns the desktop window's handle and takes nothing.
        let desktop = unsafe { GetDesktopWindow() };
        let token = ForeignWindow::from_handle(desktop).expect("the desktop window has a process");
        assert!(token.is_alive());
        let recycled = ForeignWindow::for_test(token.bits(), token.process_id().wrapping_add(4));
        assert!(!recycled.is_alive());
        assert!(!ForeignWindow::for_test(0, token.process_id()).is_alive());
    }

    #[test]
    fn a_window_has_an_owner_until_its_handle_names_nothing() {
        // SAFETY: returns the desktop window's handle and takes nothing.
        let desktop = unsafe { GetDesktopWindow() };
        let owner = window_owner(desktop.0 as isize).expect("the desktop window has an owner");
        assert_eq!(window_owner(desktop.0 as isize), Some(owner), "read twice, the same owner");
        assert_eq!(window_owner(0), None);
    }

    #[test]
    fn a_program_is_listed_by_its_full_path_or_its_file_name() {
        let path = r"C:\Games\Shooter\Shooter.EXE";
        for (entry, listed) in [
            ("shooter.exe", true),
            (r"c:\games\shooter\shooter.exe", true),
            ("Shooter.exe", false),
            ("shooter", false),
            (r"shooter\shooter.exe", false),
            (r"d:\games\shooter\shooter.exe", false),
            ("ooter.exe", false),
            ("", false),
        ] {
            assert_eq!(is_listed_program(&[entry.to_owned()], path), listed, "{entry}");
        }
        assert!(is_listed_program(&["other.exe".to_owned(), "shooter.exe".to_owned()], path));
        assert!(is_listed_program(&["a.exe".to_owned()], "a.exe"), "a path of a name alone");
        assert!(is_listed_program(&["a.exe".to_owned()], "c:/tools/A.exe"));
        assert!(!is_listed_program(&["\u{e9}.exe".to_owned()], "c:\\\u{c9}.exe"), "only ASCII letters fold");
        assert!(!is_listed_program(&[], path));
    }
}
