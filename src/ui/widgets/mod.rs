//! The widget set. M0 contains only the clock.

// Submodules.
mod clock;

// Re-exported for the bar to assemble.
pub(super) use clock::Clock;
