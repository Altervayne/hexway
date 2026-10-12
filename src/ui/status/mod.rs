//! The status panels: what the status window shows, opened from a bar's
//! status element and held with the focus. The calendar is the clock's;
//! every panel shares the popup family's chrome and its flush seam.

// Submodules.
mod calendar;
mod chrome;

pub use calendar::{
    AgendaFeed, AgendaFile, AgendaFileState, CalendarFeed, CalendarNow, CalendarPanel,
    PanelAction, PanelKey, PanelOutcome, PanelPointer, WorldClockLine, event_title,
};
pub use chrome::{PANEL_MARGIN, PanelFrame};
pub(in crate::ui) use calendar::short_date;
