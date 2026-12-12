//! The Hexway a guardian watches, opened only to wait on its end. The open
//! comes first and the start-time check after it, so the handle pins the
//! process: an id handed to another process later is never taken for it.
//! A Hexway already gone, or one whose id now names another process, opens
//! as nothing, which the guardian reads as ended.

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};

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
        // SAFETY: opens a handle that can only wait, closed on drop.
        let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, process_id) }.ok()?;
        let watched = WatchedHexway { process };
        (started != 0 && process_start(process_id) == started).then_some(watched)
    }

    /// The handle the guardian's wait is woken by.
    pub(super) fn handle(&self) -> HANDLE {
        self.process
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
}
