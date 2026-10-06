//! The widget set: the Start button, telemetry, and the clock.

// Submodules.
mod clock;
mod rate_format;
mod start_button;
mod telemetry;
mod telemetry_slot;
mod telemetry_vertical;
#[cfg(test)]
mod text_budget_tests;

pub use clock::ClockReading;
pub(super) use clock::{Clock, clock_lines};
pub(super) use start_button::{StartButton, mark_center};
pub(super) use telemetry::{Telemetry, TelemetryCells};
