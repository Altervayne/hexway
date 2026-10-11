//! The status side's singleton sections, read the same way from both files.
//! Each section is its own file.

// Submodules.
mod calendar_keys;

pub use calendar_keys::{CALENDAR_FILE_SLOTS, CalendarLayer};
pub(in crate::config) use calendar_keys::{SECTION_CALENDAR, calendar_file_key, read_calendar_section};
