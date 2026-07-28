//! The widget set: the clock and the launcher button.

// Submodules.
mod clock;
mod launcher;

// Re-exported for the bar to assemble.
pub(super) use clock::Clock;
pub(super) use launcher::LauncherButton;
