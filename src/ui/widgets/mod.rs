//! The widget set: the Start button, telemetry, the status cluster, the
//! media controls, the world clocks and the clock.

// Submodules.
mod clock;
#[cfg(test)]
mod clock_budget_tests;
mod clock_text;
mod media;
mod rate_format;
mod start_button;
mod start_picture;
mod status_cluster;
mod telemetry;
mod telemetry_slot;
mod telemetry_vertical;
mod world_clock;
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
pub(in crate::ui) use rate_format::format_rate_compact;
pub(super) use world_clock::WorldClocks;
pub use world_clock::WorldReading;
pub use media::MediaPart;
pub(in crate::ui) use media::art_key;
pub(in crate::ui) use media::{
    MediaChip, MediaChipState, button_plate, chip_parts, draw_art, draw_progress, fill_length, fill_moved,
};
pub(in crate::ui) use status_cluster::{ClusterState, StatusCluster, cluster_main, volume_glyph_rect};
