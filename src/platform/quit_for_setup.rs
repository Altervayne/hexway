//! `Hexway.QuitForSetup`: what a setup or the uninstaller posts to the host
//! of each running program of the install, Hexway's and every module's, so
//! it quits as Quit Hexway does, with no confirm, before its files change;
//! a guardian, also found by its host, ends once its Hexway has ended.
//! The host takes it as a pending event, so a handler pumping a nested loop
//! never drops it, and it is let through to an elevated program. Only these
//! two programs ask: a launch still never ends another (`single_instance.rs`
//! hands over and nothing more). The asker pins each running program's
//! process as it finds it, so an id reused afterwards is never taken for it,
//! and waits on the process, never on its windows.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, ChangeWindowMessageFilterEx, GetWindowThreadProcessId, IsHungAppWindow, MSGFLT_ALLOW,
    PostMessageW, RegisterWindowMessageW,
};
use windows::core::{PWSTR, w};

// -- Crate Imports --
use super::program_identity::{GUARDIAN, HEXWAY, PROGRAMS, ProgramIdentity};
use super::single_instance::{busy_mark, hosts_of, set_busy_mark};
use super::window::WindowHandle;
use super::taskbar_created::matches_registered_message;

// ###############
// # The request #
// ###############

static QUIT_FOR_SETUP_MESSAGE: OnceLock<u32> = OnceLock::new();

pub(super) fn quit_for_setup_message() -> u32 {
    // SAFETY: registers (or looks up) a named message; the string is static.
    *QUIT_FOR_SETUP_MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("Hexway.QuitForSetup")) })
}

/// Whether `message` is a setup or the uninstaller asking Hexway to quit. A
/// failed registration (zero) matches nothing.
pub(super) fn is_quit_for_setup(message: u32) -> bool {
    matches_registered_message(message, quit_for_setup_message())
}

/// Let the request reach `host` even when Hexway runs elevated and the
/// asker does not.
pub(super) fn allow_quit_for_setup(host: HWND) {
    let message = quit_for_setup_message();
    if message == 0 {
        return;
    }
    // SAFETY: a valid window owned by this thread; no change-filter struct.
    unsafe {
        let _ = ChangeWindowMessageFilterEx(host, message, MSGFLT_ALLOW, None);
    }
}

// ####################
// # A running Hexway #
// ####################

/// A running program of the install, found by its host, its process pinned
/// while held.
pub struct RunningHexway {
    host: HWND,
    /// `None` when the process could not be opened: it cannot be waited on.
    process: Option<HANDLE>,
    /// The program its host names.
    identity: ProgramIdentity,
}

impl RunningHexway {
    fn opened(host: HWND, process_id: u32, identity: ProgramIdentity) -> RunningHexway {
        let watch = PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
        // SAFETY: opens a handle that can also end the process, or failing
        // that one that only waits and queries; closed on drop.
        let process = unsafe {
            OpenProcess(watch | PROCESS_TERMINATE, false, process_id)
                .or_else(|_| OpenProcess(watch, false, process_id))
        }
        .ok();
        RunningHexway { host, process, identity }
    }

    /// Whether it is Hexway itself, which a run opens again, rather than a
    /// module's program, which only ends.
    pub fn is_hexway(&self) -> bool {
        self.identity == HEXWAY
    }

    /// Whether it is a Hexway's guardian, which ends once its Hexway has.
    pub fn is_guardian(&self) -> bool {
        self.identity == GUARDIAN
    }

    /// Ask it to quit, or end it at once when `end`. A guardian is only ever
    /// asked: it ends once its Hexway has, after putting the taskbar back
    /// for a Hexway that was ended holding it. Returns whether it was asked
    /// or ended.
    pub fn stop(&self, end: bool) -> bool {
        if ends_on_choice(self.identity, end) { self.end() } else { self.ask_to_quit() }
    }

    /// Whether its process could be opened, so its end can be waited on.
    pub fn watchable(&self) -> bool {
        self.process.is_some()
    }

    /// Post the request, and let the program come forward: one that holds
    /// work not saved stays and shows it. Returns whether it was posted.
    pub fn ask_to_quit(&self) -> bool {
        let mut process_id = 0;
        // SAFETY: reads the window's owner, then only grants and posts;
        // never waits on the other process.
        unsafe {
            GetWindowThreadProcessId(self.host, Some(&mut process_id));
            if process_id != 0 {
                let _ = AllowSetForegroundWindow(process_id);
            }
            PostMessageW(Some(self.host), quit_for_setup_message(), WPARAM(0), LPARAM(0)).is_ok()
        }
    }

    /// The program it runs from, as its process names it.
    pub fn program(&self) -> Option<PathBuf> {
        let process = self.process?;
        let mut buffer = vec![0u16; 32_768];
        let mut length = buffer.len() as u32;
        // SAFETY: a query handle held open by this value; the name is written
        // into `buffer`, at most `length` units.
        unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut length) }
            .ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize])))
    }

    /// What its host says it is busy with, as `mark_busy_for_setup` put it.
    pub fn busy_marks(&self) -> u32 {
        // Read under the name its own program writes them by.
        busy_mark(&self.identity, self.host)
    }

    /// Whether its window has taken no message for a while: it will not answer
    /// the request.
    pub fn hung(&self) -> bool {
        // SAFETY: reads what Windows keeps of the window's thread; never sends
        // to it.
        unsafe { IsHungAppWindow(self.host) }.as_bool()
    }

    /// End its process at once. Only on the person's explicit choice: what
    /// it was doing is lost, and nothing it holds is given back by it.
    /// Returns whether Windows ended it or it had already ended.
    pub fn end(&self) -> bool {
        let Some(process) = self.process else {
            return false;
        };
        // SAFETY: a handle held open by this value; a process that already
        // ended answers as ended.
        unsafe {
            TerminateProcess(process, 1).is_ok() || WaitForSingleObject(process, 0) == WAIT_OBJECT_0
        }
    }
}

impl WindowHandle {
    /// Say on this Hexway's host what it is busy with, for a setup to read
    /// before it asks it to quit. Zero takes the marks off.
    pub fn mark_busy_for_setup(self, marks: u32) {
        set_busy_mark(self.hwnd(), marks);
    }
}

impl Drop for RunningHexway {
    fn drop(&mut self) {
        if let Some(process) = self.process {
            // SAFETY: the handle opened by `opened`, closed once.
            unsafe {
                let _ = CloseHandle(process);
            }
        }
    }
}

/// Whether a program of `identity` is ended at once when the person chose
/// `end`: never a guardian.
fn ends_on_choice(identity: ProgramIdentity, end: bool) -> bool {
    end && identity != GUARDIAN
}

/// Every running program of the install, Hexway's first, each process
/// pinned as it is found; never this process's own.
pub fn running_hexways() -> Vec<RunningHexway> {
    let own_id = std::process::id();
    running_where(|process_id| process_id != 0 && process_id != own_id)
}

/// The running programs whose process id `kept` keeps.
fn running_where(kept: impl Fn(u32) -> bool) -> Vec<RunningHexway> {
    PROGRAMS
        .iter()
        .flat_map(|identity| {
            let hosts = hosts_of(identity).into_iter().filter(|(_, process_id)| kept(*process_id));
            hosts.map(|(host, process_id)| RunningHexway::opened(host, process_id, *identity)).collect::<Vec<_>>()
        })
        .collect()
}

/// Wait until every one of `hexways` has ended, at most `limit` for all of
/// them together. Returns whether they all ended; one that could not be
/// opened never counts as ended.
pub fn wait_for_exit(hexways: &[RunningHexway], limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    hexways.iter().all(|hexway| {
        let Some(process) = hexway.process else {
            return false;
        };
        let left = deadline.saturating_duration_since(Instant::now());
        let milliseconds = u32::try_from(left.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: a process handle held open by `hexway`.
        unsafe { WaitForSingleObject(process, milliseconds) == WAIT_OBJECT_0 }
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RunningHexway, ends_on_choice, is_quit_for_setup, quit_for_setup_message, running_where, wait_for_exit};
    use crate::platform::program_identity::{GUARDIAN, HEXPICK, HEXWAY};
    use crate::platform::window_roles::{create_host_window, host_window_of};
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::HWND;

    #[test]
    fn a_hexpick_host_takes_a_setup_s_quit_request_as_hexway_s_does() {
        use crate::platform::system_event::{SystemEvent, take_pending_system_events};
        use crate::platform::system_messages::handle_system_message;
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        let hexpick = host_window_of(&HEXPICK).expect("a Hexpick host");
        take_pending_system_events();
        let answered = handle_system_message(hexpick.handle().hwnd(), quit_for_setup_message(), WPARAM(0), LPARAM(0));
        assert!(answered.is_some());
        let pending: Vec<SystemEvent> = take_pending_system_events().events().collect();
        assert_eq!(pending, [SystemEvent::QuitForSetup], "the standalone's loop hears it and ends");
    }

    #[test]
    fn a_running_hexpick_is_found_beside_hexway_and_read_under_its_own_names() {
        let hexway = create_host_window().expect("a Hexway host");
        let hexpick = host_window_of(&HEXPICK).expect("a Hexpick host");
        // Only this test process's own hosts: never another program's.
        let own_id = std::process::id();
        let found = running_where(|process_id| process_id == own_id);
        let of = |host: HWND| found.iter().find(|running| running.host == host).expect("found");
        let (found_hexway, found_hexpick) = (of(hexway.handle().hwnd()), of(hexpick.handle().hwnd()));
        assert!(found_hexway.is_hexway() && !found_hexpick.is_hexway(), "a module only ends, never reopens");
        assert_eq!(found_hexpick.identity, HEXPICK);
        assert_eq!(found_hexway.identity, HEXWAY);
        // Hexway's busy mark on the Hexpick host is no mark of Hexpick's.
        hexpick.handle().mark_busy_for_setup(5);
        assert_eq!(found_hexpick.busy_marks(), 0);
        hexpick.handle().mark_busy_for_setup(0);
    }

    #[test]
    fn a_guardian_is_only_ever_asked_and_never_reopened() {
        assert!(ends_on_choice(HEXWAY, true) && ends_on_choice(HEXPICK, true));
        assert!(!ends_on_choice(GUARDIAN, true), "it puts the taskbar back once its Hexway is ended");
        assert!(!ends_on_choice(GUARDIAN, false) && !ends_on_choice(HEXWAY, false));
        let guardian = RunningHexway { host: HWND::default(), process: None, identity: GUARDIAN };
        assert!(guardian.is_guardian() && !guardian.is_hexway(), "a setup never opens it again");
    }

    #[test]
    fn the_request_is_its_own_message_and_never_the_null_one() {
        assert!(!is_quit_for_setup(0));
        let registered = quit_for_setup_message();
        assert_ne!(registered, 0);
        assert!(is_quit_for_setup(registered));
        assert!(!super::super::single_instance::is_show_settings(registered), "never read as a hand-over");
    }

    #[test]
    fn a_hexway_launch_never_asks_another_to_quit() {
        let source = include_str!("single_instance.rs");
        for name in ["QuitForSetup", "quit_for_setup", "running_hexways"] {
            assert!(!source.contains(name), "the hand-over never names {name}");
        }
    }

    #[test]
    fn a_host_s_busy_marks_read_back_and_none_reads_as_none() {
        let host = create_host_window().expect("a host window");
        let running = RunningHexway { host: host.handle().hwnd(), process: None, identity: HEXWAY };
        assert_eq!(running.busy_marks(), 0);
        host.handle().mark_busy_for_setup(5);
        assert_eq!(running.busy_marks(), 5);
        host.handle().mark_busy_for_setup(0);
        assert_eq!(running.busy_marks(), 0, "an idle Hexway carries no mark");
        assert!(!running.end(), "a process never opened is never ended");
    }

    #[test]
    fn the_wait_ends_when_the_process_ends_and_gives_up_at_its_limit() {
        assert!(wait_for_exit(&[], Duration::ZERO), "nothing to wait for");
        let mut quick = std::process::Command::new("cmd").args(["/c", "exit"]).spawn().expect("cmd starts");
        let ended = RunningHexway::opened(HWND::default(), quick.id(), HEXWAY);
        assert!(wait_for_exit(&[ended], Duration::from_secs(10)));
        let _ = quick.wait();
        let mut slow = std::process::Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("ping starts");
        let running = RunningHexway::opened(HWND::default(), slow.id(), HEXWAY);
        let started = Instant::now();
        assert!(!wait_for_exit(&[running], Duration::from_millis(100)));
        assert!(started.elapsed() < Duration::from_secs(5));
        let _ = slow.kill();
        let _ = slow.wait();
        let unopened = RunningHexway { host: HWND::default(), process: None, identity: HEXWAY };
        assert!(!wait_for_exit(&[unopened], Duration::from_secs(1)), "unknown is never ended");
    }
}
