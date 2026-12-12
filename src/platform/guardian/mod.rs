//! Hexway's guardian, `hexway.exe --guardian`: a small process that watches
//! one Hexway and puts the Windows taskbar back when that Hexway ends while
//! holding it. On the guardian's side: the mutex that allows one per Hexway,
//! the Hexway opened to wait on its end, and the hidden host its wait sleeps
//! on. On Hexway's side: starting it, telling it the taskbar was given back,
//! and hearing it end.

// Submodules.
mod guardian_host;
mod guardian_mutex;
mod guardian_process;
mod watched_hexway;

pub use guardian_host::{GuardWake, GuardianHost};
pub use guardian_mutex::GuardianMutex;
pub use guardian_process::GuardianProcess;
pub use watched_hexway::WatchedHexway;
