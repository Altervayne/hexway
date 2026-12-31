//! The widget set: the Start button, telemetry, Hexway's indicators, the
//! status cluster, the media controls, the world clocks, the clock, the
//! Notifications and History elements, a top bar's run and watch chips and
//! the name and the menus of the app in front, and the person's avatar.

// Submodules.
mod app_entry;
mod app_name;
mod avatar;
mod bar_chip;
mod bell;
mod clock;
#[cfg(test)]
mod clock_budget_tests;
mod clock_text;
mod history_button;
pub(in crate::ui) mod indicator;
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

pub(in crate::ui) use app_name::{AppNameCell, CHEVRON_ALONE, LEAST_NAME};
pub(in crate::ui) use app_entry::AppEntryCell;
pub use app_entry::AppEntries;
pub use app_name::{APP_NAME_TEXT, AppName};
pub use avatar::AVATAR_SIDE;
pub(in crate::ui) use bar_chip::BarChipCell;
pub use bar_chip::{BAR_CHIP_TEXT, BarChip, BarChipKind, BarChips, ChipSize};
pub(in crate::ui) use avatar::{avatar_box, avatar_request, draw_avatar};
pub(super) use bell::Bell;
#[cfg(test)]
pub(in crate::ui) use bell::bell_wide_row;
pub(super) use clock::Clock;
pub use clock_text::ClockReading;
pub(super) use history_button::HistoryButton;
pub(super) use clock_text::clock_lines;
pub(in crate::ui) use clock_text::{DAY, MONTHS, MONTHS_SHORT, WEEKDAYS, WEEKDAYS_SHORT};
pub(super) use start_button::{StartButton, logo_center};
#[cfg(test)]
pub(in crate::ui) use start_button::field_frame;
pub use start_picture::StartPicture;
pub(super) use telemetry::{Telemetry, TelemetryCells};
pub(in crate::ui) use telemetry::telemetry_main;
#[cfg(test)]
pub(in crate::ui) use telemetry::{telemetry_cells, telemetry_content, telemetry_slot_rects};
#[cfg(test)]
pub(in crate::ui) use telemetry_vertical::wide_row_parts;
pub(in crate::ui) use rate_format::format_rate_compact;
pub(super) use world_clock::WorldClocks;
pub use world_clock::WorldReading;
pub(super) use indicator::Indicator;
pub use media::MediaPart;
pub(in crate::ui) use media::art_key;
pub(in crate::ui) use media::{
    MediaChip, MediaChipState, button_plate, chip_parts, draw_art, draw_progress, fill_length, fill_moved,
};
pub(in crate::ui) use status_cluster::{ClusterState, StatusCluster, cluster_main, volume_glyph_rect};
#[cfg(test)]
pub(in crate::ui) use status_cluster::{WIDE_WORDS as STATUS_WIDE_WORDS, glyph_rects};
