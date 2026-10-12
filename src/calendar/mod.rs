//! Dates, weeks, zones and the calendar files Hexway reads, pure std. Civil
//! dates and instants, the regional week rules, and zones behind an injected
//! provider serve Start's date and time answers. The reader (lines, events,
//! repeat rules, a file's own zones, the agenda and the file source) turns a
//! local `.ics` file into the instances a window of days needs, under caps a
//! hostile file cannot pass: 16 MB, 20,000 events, 100,000 steps per repeat
//! and 2 s of worker time per file. The merged agenda and the six-row month
//! are what the calendar panel draws from.

// Submodules.
mod agenda;
mod budget;
mod civil;
mod file_zone;
#[cfg(test)]
mod hostile_tests;
mod ics;
mod instances;
mod merged;
#[cfg(test)]
mod merged_tests;
mod month_grid;
mod place_time;
#[cfg(test)]
mod reader_tests;
mod reader_time;
mod recurrence;
mod regional;
mod report;
mod source;
#[cfg(test)]
mod source_tests;
#[cfg(test)]
mod test_support;
mod weeks;
mod zone;
mod zone_book;

pub use agenda::Window;
pub use budget::Stopwatch;
pub use civil::{CivilDate, SECONDS_PER_DAY, WallTime, Weekday};
pub use merged::{AgendaItem, MergedAgenda};
pub use month_grid::{GRID_DAYS, month_grid, month_step};
pub use place_time::PlaceTime;
pub use regional::{DateOrder, RegionalFormat};
pub use source::{CalendarFile, Fetched, FileIdentity, FileState, fetch, identity_now};
pub use weeks::{FirstWeek, WeekRule};
pub use zone::{FixedOffset, ZoneProvider, ZoneRules, wall_of_instant};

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
