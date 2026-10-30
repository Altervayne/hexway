//! What the calendar panel is handed: the moment, the region's week rule,
//! the agenda with each set file's state by its name (unless it is turned
//! off), and the world clocks, their zones read from Windows' own data at
//! each feed. Week numbers and the today-hexagon follow the panels' style: on
//! with console, and the hexagon with its detail on premium. Seconds follow
//! the bar clock's rule: console, or the clock's own setting.

// -- Std Imports --
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::SlotReport;
use crate::app::state::AppState;
use crate::calendar::{FileState, PlaceTime, WeekRule, ZoneProvider};
use crate::config::{BarStyle, CalendarPath, Detail, EffectiveLook, calendar_file_name};
use crate::platform::WindowsZones;
use crate::ui::copy::world_clock_name;
use crate::ui::{
    AgendaFeed, AgendaFile, AgendaFileState, CalendarFeed, CalendarNow, WorldClockLine,
};

/// A file's state as the panel and the settings rows name it.
pub(in crate::app::state) fn file_state(report: SlotReport, current: bool) -> AgendaFileState {
    if report.refused.is_some() {
        return AgendaFileState::Unreadable;
    }
    match (current, report.state) {
        (false, _) | (true, None | Some(FileState::Unread)) => AgendaFileState::Reading,
        (true, Some(FileState::Ready)) => AgendaFileState::Ready,
        (true, Some(FileState::Stale)) => AgendaFileState::Stale,
        (true, Some(FileState::InUse)) => AgendaFileState::InUse,
        (true, Some(FileState::Missing)) => AgendaFileState::Missing,
        (true, Some(_)) => AgendaFileState::Unreadable,
    }
}

/// Whether the panel's header shows seconds: the bar clock's rule, on the
/// panels' style.
pub(in crate::app::state) fn panel_shows_seconds(look: &EffectiveLook) -> bool {
    look.start_style.shows_seconds(look.clock_seconds)
}

/// The feed at `now`: what the panels' style says of `look` (week numbers,
/// the hexagon, seconds), with the week rule, agenda and world clocks given.
pub(in crate::app::state) fn feed_of(
    look: &EffectiveLook,
    (now, weeks): (CalendarNow, WeekRule),
    (agenda, world): (AgendaFeed, Vec<WorldClockLine>),
) -> CalendarFeed {
    let console = look.start_style == BarStyle::Console;
    CalendarFeed {
        now,
        weeks,
        week_numbers: console,
        today_hexagon: console || look.details.contains(Detail::TodayHexagon),
        seconds: panel_shows_seconds(look),
        agenda,
        world,
    }
}

impl AppState {
    /// The feed for the calendar panel at `now`.
    pub(in crate::app::state) fn calendar_feed(&self, now: CalendarNow) -> CalendarFeed {
        let weeks = self.calendar.region().weeks;
        feed_of(&self.settings.effective.look, (now, weeks), (self.agenda_feed(), self.world_clock_lines()))
    }

    /// The agenda part: none with no file set, else the agenda held and
    /// each set file by its name.
    pub(in crate::app::state) fn agenda_feed(&self) -> AgendaFeed {
        if !self.settings.effective.calendar_agenda {
            return AgendaFeed::Off;
        }
        if !self.calendar_file_set() {
            return AgendaFeed::NoFile;
        }
        let paths = self.calendar_slots();
        let reports = self.calendar.slot_reports(&paths);
        let files = self
            .settings
            .effective
            .calendar_files
            .iter()
            .zip(paths.iter().zip(reports))
            .filter_map(|(file, (path, (report, current)))| {
                let file = file.as_ref()?;
                let state = match path {
                    CalendarPath::SameAs(_) | CalendarPath::HexwayFolder | CalendarPath::NotLocal => {
                        AgendaFileState::Unreadable
                    }
                    _ => file_state(report, current),
                };
                Some(AgendaFile {
                    name: calendar_file_name(file),
                    state,
                    updated: report.updated,
                })
            })
            .collect();
        AgendaFeed::Files {
            merged: Rc::clone(self.calendar.merged()),
            covers: self.calendar.window,
            browse: self.calendar.browse.as_ref().map(|(range, merged)| (*range, Rc::clone(merged))),
            files,
        }
    }

    /// The world clocks whose zones Windows knows, now.
    pub(in crate::app::state) fn world_clock_lines(&self) -> Vec<WorldClockLine> {
        let clocks = &self.settings.effective.world_clocks;
        if clocks.iter().all(Option::is_none) {
            return Vec::new();
        }
        let zones = WindowsZones;
        let local = zones.local();
        let Ok(elapsed) = SystemTime::now().duration_since(UNIX_EPOCH) else {
            return Vec::new();
        };
        let instant = elapsed.as_secs() as i64;
        let catalog = self.catalog();
        clocks
            .iter()
            .flatten()
            .filter_map(|clock| {
                let rules = zones.resolve(&clock.zone)?;
                let time = PlaceTime::at(rules.as_ref(), local.as_ref(), instant)?;
                Some(WorldClockLine {
                    name: world_clock_name(clock.label.as_deref(), &clock.zone, catalog),
                    from_local: time.offset - local.offset_at(instant),
                    time,
                })
            })
            .collect()
    }
}
