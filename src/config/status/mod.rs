//! The status side's singleton sections, read the same way from both files,
//! and the calendar paths as the reader takes them. Each section is its own
//! file.

// Submodules.
mod calendar_keys;
mod calendar_paths;
mod world_clock_keys;

pub use calendar_keys::{CALENDAR_FILE_SLOTS, CalendarLayer};
pub(in crate::config) use calendar_keys::{
    KEY_AGENDA, KEY_NEXT_EVENT, SECTION_CALENDAR, calendar_file_key, read_calendar_section,
};
pub use calendar_paths::{CalendarPath, calendar_file_name, calendar_paths, hexway_folders};
pub use world_clock_keys::{WORLD_CLOCK_SLOTS, WorldClock, WorldClockLayer};
pub(in crate::config) use world_clock_keys::{
    WORLD_CLOCK_KEYS, read_world_clocks, world_label_key, world_zone_key,
};
