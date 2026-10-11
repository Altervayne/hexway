//! The widget set: the Start button, telemetry, and the clock.

// Submodules.
mod clock;
#[cfg(test)]
mod clock_budget_tests;
mod clock_text;
mod rate_format;
mod start_button;
mod start_picture;
mod telemetry;
mod telemetry_slot;
mod telemetry_vertical;
#[cfg(test)]
mod text_budget_tests;

pub(super) use clock::Clock;
pub use clock_text::ClockReading;
pub(super) use clock_text::clock_lines;
pub(in crate::ui) use clock_text::{DAY, MONTHS, MONTHS_SHORT, WEEKDAYS, WEEKDAYS_SHORT};
pub(super) use start_button::{StartButton, mark_center};
pub use start_picture::StartPicture;
pub(in crate::ui) use start_picture::{container as start_container, draw_start_picture};
pub(super) use telemetry::{Telemetry, TelemetryCells};
