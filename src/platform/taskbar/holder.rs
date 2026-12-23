//! The process that holds the Windows taskbar's place, as the restore record
//! names it: its id and its creation time, so a process that reuses the id
//! is never taken for the holder. One that has ended is not running, though
//! Windows still opens it by its id, with its times, for as long as anyone
//! keeps a handle to it, and the guardian keeps one.

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};

// -- Crate Imports --
use crate::platform::foreign::process_start;

/// This process's id and creation time.
pub fn own_process() -> (u32, u64) {
    // SAFETY: reads this process's id.
    let id = unsafe { GetCurrentProcessId() };
    (id, process_start(id))
}

/// Whether the process `id` runs and started at `started`.
pub fn process_runs(id: u32, started: u64) -> bool {
    started != 0 && process_start(id) == started && !has_ended(id)
}

/// Whether the process `id`, still open somewhere, has ended. One that
/// cannot be asked counts as running: its hold is then left alone.
fn has_ended(id: u32) -> bool {
    // SAFETY: opens a handle that can only wait, closed below.
    let Ok(process) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, id) }) else {
        return false;
    };
    // SAFETY: a look that never waits, on the handle opened above.
    let ended = unsafe { WaitForSingleObject(process, 0) } == WAIT_OBJECT_0;
    // SAFETY: the handle opened above, closed once.
    let _ = unsafe { CloseHandle(process) };
    ended
}

#[cfg(test)]
mod tests {
    use super::{own_process, process_runs};
    use crate::platform::foreign::process_start;
    use std::process::{Command, Stdio};

    #[test]
    fn a_process_that_ended_does_not_run_while_a_handle_to_it_is_kept() {
        let mut child = Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn().expect("ping starts");
        let (id, started) = (child.id(), process_start(child.id()));
        let ran = process_runs(id, started);
        child.kill().expect("ping ends");
        child.wait().expect("ping has ended");
        assert!(ran, "it ran");
        assert_eq!(process_start(id), started, "the kept handle still answers for it");
        assert!(!process_runs(id, started));
    }

    #[test]
    fn a_process_runs_only_under_its_own_start_time() {
        let (id, started) = own_process();
        assert!(process_runs(id, started));
        assert!(!process_runs(id, started + 1), "the id was reused");
        assert!(!process_runs(id, 0), "no start time");
    }
}
