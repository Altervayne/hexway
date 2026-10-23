//! Waiting for a process to end, by its id: the uninstaller's finisher waits
//! for the uninstaller that started it before it removes that program. The
//! process is opened as soon as the finisher starts. An id no process holds
//! counts as ended; one handed to another process meanwhile costs at most
//! the wait, since the finisher removes nothing but a byte-identical copy
//! of itself.

// -- Std Imports --
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};

/// Wait at most `limit` for the process `process_id` to end; `Duration::MAX`
/// waits without a limit. Returns whether it ended, or no process could be
/// opened by that id.
pub fn wait_for_process_end(process_id: u32, limit: Duration) -> bool {
    // SAFETY: opens a handle that can only wait, closed below.
    let Ok(process) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, process_id) }) else {
        return true;
    };
    // SAFETY: a handle opened above; the wait reads it only.
    let ended = unsafe { WaitForSingleObject(process, wait_milliseconds(limit)) } == WAIT_OBJECT_0;
    // SAFETY: the handle opened above, closed once.
    unsafe {
        let _ = CloseHandle(process);
    }
    ended
}

/// `limit` in the wait's milliseconds; one too long to count waits without
/// a limit.
fn wait_milliseconds(limit: Duration) -> u32 {
    u32::try_from(limit.as_millis()).unwrap_or(INFINITE)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{INFINITE, wait_for_process_end, wait_milliseconds};
    use std::time::Duration;

    #[test]
    fn the_longest_limit_waits_without_one() {
        assert_eq!(wait_milliseconds(Duration::MAX), INFINITE);
        assert_eq!(wait_milliseconds(Duration::from_secs(30)), 30_000);
        assert_eq!(wait_milliseconds(Duration::ZERO), 0);
    }

    #[test]
    fn a_process_that_runs_is_waited_for_and_one_that_ended_is_gone() {
        let own = std::process::id();
        assert!(!wait_for_process_end(own, Duration::from_millis(10)), "this test still runs");
        let mut child = std::process::Command::new("cmd").args(["/c", "exit"]).spawn().expect("cmd runs");
        let id = child.id();
        child.wait().expect("ended");
        assert!(wait_for_process_end(id, Duration::from_millis(10)));
    }
}
