//! `Hexway.QuitForSetup`: what a setup or the uninstaller posts to a running
//! Hexway's host so it quits as Quit Hexway does, with no confirm, before its
//! files change. The host takes it as a pending event, so a handler pumping a
//! nested loop never drops it, and it is let through to an elevated Hexway.
//! Only these two programs ask: a Hexway launch still never ends another
//! (`single_instance.rs` hands over and nothing more). The asker pins each
//! running Hexway's process as it finds it, so an id reused afterwards is
//! never taken for it, and waits on the process, never on its windows.

// -- Std Imports --
use std::sync::OnceLock;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, MSGFLT_ALLOW, PostMessageW, RegisterWindowMessageW,
};
use windows::core::w;

// -- Crate Imports --
use super::single_instance::other_hosts;
use super::taskbar_created::matches_registered_message;

// ###############
// # The request #
// ###############

static QUIT_FOR_SETUP_MESSAGE: OnceLock<u32> = OnceLock::new();

fn quit_for_setup_message() -> u32 {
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

/// A running Hexway, found by its host, its process pinned while held.
pub struct RunningHexway {
    host: HWND,
    /// `None` when the process could not be opened: it cannot be waited on.
    process: Option<HANDLE>,
}

impl RunningHexway {
    fn opened(host: HWND, process_id: u32) -> RunningHexway {
        let access = PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
        // SAFETY: opens a wait-and-query handle, closed on drop.
        let process = unsafe { OpenProcess(access, false, process_id) }.ok();
        RunningHexway { host, process }
    }

    /// Whether its process could be opened, so its end can be waited on.
    pub fn watchable(&self) -> bool {
        self.process.is_some()
    }

    /// Post the request. Returns whether it was posted.
    pub fn ask_to_quit(&self) -> bool {
        // SAFETY: only posts; never waits on the other process.
        unsafe { PostMessageW(Some(self.host), quit_for_setup_message(), WPARAM(0), LPARAM(0)) }.is_ok()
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

/// Every running Hexway, each process pinned as it is found.
pub fn running_hexways() -> Vec<RunningHexway> {
    other_hosts(HWND::default())
        .into_iter()
        .map(|(host, process_id)| RunningHexway::opened(host, process_id))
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
    use super::{RunningHexway, is_quit_for_setup, quit_for_setup_message, wait_for_exit};
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::HWND;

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
    fn the_wait_ends_when_the_process_ends_and_gives_up_at_its_limit() {
        assert!(wait_for_exit(&[], Duration::ZERO), "nothing to wait for");
        let mut quick = std::process::Command::new("cmd").args(["/c", "exit"]).spawn().expect("cmd starts");
        let ended = RunningHexway::opened(HWND::default(), quick.id());
        assert!(wait_for_exit(&[ended], Duration::from_secs(10)));
        let _ = quick.wait();
        let mut slow = std::process::Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("ping starts");
        let running = RunningHexway::opened(HWND::default(), slow.id());
        let started = Instant::now();
        assert!(!wait_for_exit(&[running], Duration::from_millis(100)));
        assert!(started.elapsed() < Duration::from_secs(5));
        let _ = slow.kill();
        let _ = slow.wait();
        let unopened = RunningHexway { host: HWND::default(), process: None };
        assert!(!wait_for_exit(&[unopened], Duration::from_secs(1)), "unknown is never ended");
    }
}
