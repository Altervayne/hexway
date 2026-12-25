//! Whose copy it is: the program owning the clipboard, and the ones that
//! were in front. The owner is often a hidden helper window, sometimes of
//! another program than the one the person sees, and may be none. A program
//! can hide or close as soon as it has copied, so both are noted at every
//! change of a burst, and all of them count.

// -- Std Imports --
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::System::DataExchange::GetClipboardOwner;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetSystemMetrics, IsHungAppWindow, SM_REMOTESESSION, SMTO_NORMAL};

// -- Crate Imports --
use super::source::ClipboardSource;
use crate::platform::foreign::{app_process, process_facts, process_of};
use crate::platform::shell_wait::answers_ping;

/// How long one message waits for a window's answer.
const ANSWER_WAIT: Duration = Duration::from_millis(250);

/// The window that owns the clipboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Owner {
    /// The window's bits, which Windows gives to another window later: they
    /// name this one only beside its process.
    pub(super) window: isize,
    pub(super) process: u32,
    /// The full path of its program, when it can be read.
    pub(super) program: Option<String>,
}

/// Where a copy comes from, as far as it was seen; programs are full paths.
#[derive(Clone, Default)]
pub(super) struct Origin {
    /// Oldest first; none when the clipboard never had one.
    pub(super) owners: Vec<Owner>,
    /// The programs in front.
    pub(super) fronts: Vec<String>,
    /// Hexway runs in a remote session.
    pub(super) remote_session: bool,
}

/// Counts in place of the programs, which are never said.
impl std::fmt::Debug for Origin {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Origin({} owners, {} fronts)", self.owners.len(), self.fronts.len())
    }
}

impl Owner {
    /// Whether both are one window, whatever is known of its program.
    pub(super) fn is_window_of(&self, other: &Owner) -> bool {
        (self.window, self.process) == (other.window, other.process)
    }
}

impl Origin {
    /// Note who owns the clipboard and what is in front now. The owner of now
    /// is the last of `owners`, seen before or not.
    pub(super) fn note(&mut self, clipboard: &dyn ClipboardSource) {
        self.remote_session = clipboard.remote_session();
        if let Some(owner) = clipboard.owner() {
            self.owners.retain(|seen| *seen != owner);
            self.owners.push(owner);
        }
        if let Some(front) = clipboard.front().filter(|front| !self.fronts.contains(front)) {
            self.fronts.push(front);
        }
    }

    /// Count what was seen of `other`, an earlier origin, too.
    pub(super) fn join(&mut self, other: &Origin) {
        let older = other.owners.iter().filter(|owner| !self.owners.contains(owner)).cloned();
        self.owners = older.chain(self.owners.iter().cloned()).collect();
        self.fronts.extend(other.fronts.iter().filter(|front| !self.fronts.contains(front)).cloned().collect::<Vec<_>>());
    }

    /// This, with all that is known of the window that owned `earlier` last.
    pub(super) fn with_window_of(mut self, earlier: &Origin) -> Origin {
        let Some(last) = earlier.owners.last() else {
            return self;
        };
        let owners = earlier.owners.iter().filter(|owner| owner.is_window_of(last)).cloned().collect();
        self.join(&Origin { owners, ..Origin::default() });
        self
    }

    pub(super) fn owner_programs(&self) -> impl Iterator<Item = &String> {
        self.owners.iter().filter_map(|owner| owner.program.as_ref())
    }

    /// The file name of the program that owned the clipboard last.
    pub(super) fn source(&self) -> Option<String> {
        self.owner_programs().last().map(|path| file_name(path).to_owned())
    }
}

/// The window owning the clipboard. The clipboard is not opened.
pub(super) fn clipboard_owner() -> Option<Owner> {
    // SAFETY: returns the owner window's handle and takes nothing.
    let window = unsafe { GetClipboardOwner() }.ok()?;
    Some(Owner { window: window.0 as isize, process: process_of(window)?, program: program_of(window) })
}

/// Whether the window of `owner` is still there.
pub(super) fn window_lives(owner: &Owner) -> bool {
    process_of(HWND(owner.window as *mut _)) == Some(owner.process)
}

/// Whether the window of `owner` is there and handles a message soon. One
/// being destroyed handles none, but Windows reports what still waits for it
/// as answered once it is gone: only a window there afterwards has answered.
pub(super) fn window_answers(owner: &Owner) -> bool {
    window_lives(owner) && answers_ping(owner.window, ANSWER_WAIT, SMTO_NORMAL) && window_lives(owner)
}

/// Whether Windows calls the window owning the clipboard not responding.
pub(super) fn clipboard_owner_hung() -> bool {
    // SAFETY: both only read window state, the second on any handle.
    unsafe { GetClipboardOwner().is_ok_and(|window| IsHungAppWindow(window).as_bool()) }
}

/// The program in front.
pub(super) fn front_program() -> Option<String> {
    // SAFETY: returns the foreground window's handle and takes nothing.
    program_of(unsafe { GetForegroundWindow() })
}

/// Whether this process runs in a remote session.
pub(super) fn in_remote_session() -> bool {
    // SAFETY: reads one system metric; no pointers.
    unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
}

/// The full path of the program whose app `window` shows.
fn program_of(window: HWND) -> Option<String> {
    let path = process_facts(app_process(window)?).image_path;
    (!path.is_empty()).then_some(path)
}

/// The file name of the program at `path`.
pub(super) fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{file_name, program_of};
    use windows::Win32::Foundation::HWND;

    #[test]
    fn a_program_is_named_without_its_folder() {
        assert_eq!(file_name(r"C:\Program Files\App\App.exe"), "App.exe");
        assert_eq!(file_name("app.exe"), "app.exe");
    }

    #[test]
    fn no_window_has_no_program() {
        assert_eq!(program_of(HWND::default()), None);
    }
}
