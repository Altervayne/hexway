//! The widget set: the clock, the launcher button, and the memory readout.

// Submodules.
mod clock;
mod launcher;
mod memory;

// Re-exported for the bar to assemble.
pub(super) use clock::Clock;
pub(super) use launcher::LauncherButton;
pub(super) use memory::{MemoryReadout, SharedMemoryLoad};
