//! The process that holds the Windows taskbar's place, as the restore record
//! names it: its id and its creation time, so a process that reuses the id
//! is never taken for the holder.

// -- Windows Imports --
use windows::Win32::System::Threading::GetCurrentProcessId;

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
    started != 0 && process_start(id) == started
}
