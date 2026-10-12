//! The ICS reader: bytes unfolded into logical lines, each line read as a
//! property, the properties gathered into the events and zones of a file,
//! under the caps a hostile file meets.

// Submodules.
mod content_line;
mod event_draft;
#[cfg(test)]
mod ics_tests;
mod reader;
mod records;
mod unfold;
mod values;

#[cfg(test)]
pub use reader::EVENT_CAP;
pub use reader::read_calendar;
#[cfg(test)]
pub use records::ObservanceRecord;
pub use records::{EventEnd, EventRecord, ParsedCalendar, ZoneRecord};
pub use unfold::{opens_as_calendar, without_mark};
pub use values::{DateValue, parse_date, parse_date_time};
