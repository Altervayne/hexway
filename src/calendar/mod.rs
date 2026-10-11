//! Dates, weeks, zones and the calendar files Hexway reads, pure std. Civil
//! dates and instants, the regional week rules, and zones behind an injected
//! provider serve Start's date and time answers. The reader (lines, events,
//! repeat rules, a file's own zones, the agenda and the file source) turns a
//! local `.ics` file into the instances a window of days needs, under caps a
//! hostile file cannot pass: 16 MB, 20,000 events, 100,000 steps per repeat
//! and 2 s of worker time per file.

// Submodules.
#[cfg(test)]
mod agenda;
#[cfg(test)]
mod budget;
mod civil;
#[cfg(test)]
mod file_zone;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod ics;
#[cfg(test)]
mod instances;
mod place_time;
#[cfg(test)]
mod reader_tests;
#[cfg(test)]
mod reader_time;
#[cfg(test)]
mod recurrence;
mod regional;
#[cfg(test)]
mod report;
#[cfg(test)]
mod source;
#[cfg(test)]
mod source_tests;
#[cfg(test)]
mod test_support;
mod weeks;
mod zone;
#[cfg(test)]
mod zone_book;

pub use civil::{CivilDate, WallTime, Weekday};
pub use place_time::PlaceTime;
pub use regional::{DateOrder, RegionalFormat};
pub use weeks::{FirstWeek, WeekRule};
pub use zone::{FixedOffset, ZoneProvider, ZoneRules, wall_of_instant};

// TODO: drop `cfg(test)` from the reader's modules above when the agenda
// worker calls `CalendarFile::refresh`; nothing in the running app reads a
// calendar file before then, so they compile for their tests alone.

// ##############
// # Line guard #
// ##############

#[cfg(test)]
mod tests {
    // Each file holds one part of the reader or the date maths; the cap
    // counts the lines above a file's test module.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    #[test]
    fn every_calendar_file_stays_within_the_line_cap() {
        crate::line_cap::assert_code_lines_within("src/calendar", MAXIMUM_CODE_LINES_PER_FILE);
    }
}
