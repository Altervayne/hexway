//! What the calendar panel is handed: the moment it shows, how the person's
//! region counts weeks, the agenda read from the calendar files with each
//! file's state, and the world clocks. The application builds it; the panel
//! only reads it.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use crate::calendar::{CivilDate, MergedAgenda, PlaceTime, WeekRule, Window};

/// The local day and time the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarNow {
    pub today: CivilDate,
    /// Seconds since local midnight.
    pub second: u32,
}

impl CalendarNow {
    /// The moment as a wall time counted from 1970, the frame instances'
    /// local times are compared in.
    pub(super) fn wall_seconds(self) -> i64 {
        crate::calendar::WallTime {
            date: self.today,
            second: self.second,
        }
        .wall_seconds()
    }
}

/// Where one calendar file stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgendaFileState {
    /// Its first read is under way.
    Reading,
    Ready,
    /// A read met a write or ran out of time: the last good events show.
    Stale,
    /// Another program holds it and nothing was read yet: it is tried again.
    InUse,
    /// No file at its path.
    Missing,
    /// Refused, too large, not a calendar, or too slow to read.
    Unreadable,
}

/// One calendar file as the panel names it: by its file name alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgendaFile {
    pub name: String,
    pub state: AgendaFileState,
    /// The local day it was last written, when known.
    pub updated: Option<CivilDate>,
}

/// The agenda part of the panel.
#[derive(Clone, Debug)]
pub enum AgendaFeed {
    /// No calendar file is set: the month and its link to Settings only.
    NoFile,
    /// The agenda is turned off: the month alone, no link.
    Off,
    Files {
        merged: Rc<MergedAgenda>,
        /// The days `merged` covers, once read.
        covers: Option<Window>,
        /// A range read past `covers`, for a month browsed beyond it.
        browse: Option<(Window, Rc<MergedAgenda>)>,
        files: Vec<AgendaFile>,
    },
}

/// One world clock's line in the header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldClockLine {
    pub name: String,
    pub time: PlaceTime,
    /// Its offset less the local one, in seconds.
    pub from_local: i32,
}

/// Everything the panel shows that does not come from its own state.
#[derive(Clone, Debug)]
pub struct CalendarFeed {
    pub now: CalendarNow,
    pub weeks: WeekRule,
    pub week_numbers: bool,
    /// Today as the hexagon, else a disc.
    pub today_hexagon: bool,
    /// The header's time shows seconds.
    pub seconds: bool,
    pub agenda: AgendaFeed,
    pub world: Vec<WorldClockLine>,
}
