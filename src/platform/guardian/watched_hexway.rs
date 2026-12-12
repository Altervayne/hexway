//! The Hexway a guardian watches, opened to wait on its end and, when the
//! person chooses to end a Hexway that stopped responding, to end it. The
//! open comes first and the start-time check after it, so the handle pins
//! the process: an id handed to another process later is never taken for it.
//! A Hexway already gone, or one whose id now names another process, opens
//! as nothing, which the guardian reads as ended.

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
};

// -- Crate Imports --
use crate::platform::foreign::process_start;

/// An open wait on a Hexway process's end, closed on drop.
pub struct WatchedHexway {
    process: HANDLE,
}

impl WatchedHexway {
    /// Open the process `process_id` that started at `started`, or `None`
    /// when no such process runs.
    pub fn open(process_id: u32, started: u64) -> Option<WatchedHexway> {
        // SAFETY: opens a handle that waits and can end the process, or
        // failing that one that only waits; closed on drop.
        let process = unsafe {
            OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, process_id)
                .or_else(|_| OpenProcess(PROCESS_SYNCHRONIZE, false, process_id))
        }
        .ok()?;
        let watched = WatchedHexway { process };
        (started != 0 && process_start(process_id) == started).then_some(watched)
    }

    /// The handle the guardian's wait is woken by.
    pub(super) fn handle(&self) -> HANDLE {
        self.process
    }

    /// End the process at once, on the person's choice only: what it was
    /// doing is lost. Returns whether Windows ends it or it has already
    /// ended; its end is then waited on like any other.
    pub fn end(&self) -> bool {
        // SAFETY: a handle held open by this value; a process that already
        // ended answers as ended.
        unsafe { TerminateProcess(self.process, 1).is_ok() || WaitForSingleObject(self.process, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for WatchedHexway {
    fn drop(&mut self) {
        // SAFETY: the handle opened by `open`, closed once.
        unsafe {
            let _ = CloseHandle(self.process);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::WatchedHexway;
    use crate::platform::foreign::process_start;
    use crate::platform::own_process;

    #[test]
    fn only_the_process_that_started_then_opens() {
        let (id, started) = own_process();
        assert!(WatchedHexway::open(id, started).is_some(), "this test process runs");
        assert!(WatchedHexway::open(id, started + 1).is_none(), "an id that now names another process");
        assert!(WatchedHexway::open(id, 0).is_none(), "an unknown start");
        let mut child = std::process::Command::new("cmd").args(["/c", "exit"]).spawn().expect("cmd runs");
        let gone = child.id();
        child.wait().expect("ended");
        assert!(WatchedHexway::open(gone, started).is_none(), "gone before the open");
    }

    #[test]
    fn an_end_ends_the_process_it_watches() {
        let mut slow = std::process::Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("ping starts");
        let watched = WatchedHexway::open(slow.id(), process_start(slow.id())).expect("ping runs");
        assert!(watched.end());
        let status = slow.wait().expect("ended");
        assert_eq!(status.code(), Some(1), "ended by the guardian's code");
        assert!(watched.end(), "one already ended reads as ended");
    }
}
