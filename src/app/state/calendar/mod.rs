//! The calendar on the UI thread: the agenda the worker last read and each
//! file's state, the day and zone it was read for, a month browsed past them,
//! and the person's regional week rule. The calendar files are read when the
//! panel opens, when a file changes while the bar shows the next event, when
//! the day turns, when the clock, the zone or the region changes, and again
//! after a wait while another program holds one. A zone change shows as the
//! local offset moving between two of the clock's ticks, as well as through
//! Windows' own notice.

// Submodules.
mod agenda_slots;
mod agenda_watch;
mod agenda_worker;
#[cfg(test)]
mod agenda_worker_tests;
mod calendar_feed;
mod calendar_settings;
#[cfg(test)]
mod calendar_state_tests;
mod moment;
mod next_event;
mod world_clocks;

// -- Std Imports --
use std::rc::Rc;
use std::time::Duration;

// -- Crate Imports --
use super::AppState;
use crate::app::request_worker::take_outcomes;
use crate::calendar::{MergedAgenda, RegionalFormat, Window};
use crate::config::{CALENDAR_FILE_SLOTS, CalendarPath, calendar_paths, hexway_folders};
use crate::platform::regional_format;
use moment::Moment;

pub(in crate::app) use agenda_worker::{AgendaWorker, Refusal, SlotReport};
pub(super) use calendar_feed::panel_shows_seconds;
pub(super) use moment::{clock_reading, local_moment};

/// What the UI thread keeps of the calendar.
pub(super) struct CalendarState {
    /// The newest request sent, and the request the agenda held answers.
    asked: u64,
    held: u64,
    /// The slots of the newest request, and of the one held.
    asked_paths: Option<[CalendarPath; CALENDAR_FILE_SLOTS]>,
    held_paths: Option<[CalendarPath; CALENDAR_FILE_SLOTS]>,
    merged: Rc<MergedAgenda>,
    /// The days `merged` covers.
    window: Option<Window>,
    /// The range browsed past `window` and what it holds, and the range the
    /// panel asks for now.
    browse: Option<(Window, Rc<MergedAgenda>)>,
    browse_wanted: Option<Window>,
    slots: [SlotReport; CALENDAR_FILE_SLOTS],
    /// Zone changes seen since startup: each one expands the agenda again.
    zone_epoch: u64,
    region: RegionalFormat,
    last: Option<Moment>,
    /// The wait before a file another program holds is read again.
    retry: Option<Duration>,
}

impl CalendarState {
    pub(super) fn new() -> CalendarState {
        CalendarState {
            asked: 0,
            held: 0,
            asked_paths: None,
            held_paths: None,
            merged: Rc::new(MergedAgenda::default()),
            window: None,
            browse: None,
            browse_wanted: None,
            slots: [SlotReport::default(); CALENDAR_FILE_SLOTS],
            zone_epoch: 0,
            region: regional_format(),
            last: None,
            retry: None,
        }
    }

    pub(super) fn region(&self) -> RegionalFormat {
        self.region
    }

    pub(super) fn merged(&self) -> &Rc<MergedAgenda> {
        &self.merged
    }

    /// Each slot's report, and whether it answers the slots as they are now.
    pub(super) fn slot_reports(
        &self,
        paths: &[CalendarPath; CALENDAR_FILE_SLOTS],
    ) -> [(SlotReport, bool); CALENDAR_FILE_SLOTS] {
        std::array::from_fn(|slot| {
            let current = self
                .held_paths
                .as_ref()
                .is_some_and(|held| held[slot] == paths[slot]);
            (self.slots[slot], current)
        })
    }

}

impl AppState {
    /// The slots as the reader takes them now.
    pub(super) fn calendar_slots(&self) -> [CalendarPath; CALENDAR_FILE_SLOTS] {
        calendar_paths(&self.settings.effective.calendar_files)
    }

    /// Whether any calendar file is set.
    pub(super) fn calendar_file_set(&self) -> bool {
        self.settings.effective.calendar_files.iter().any(Option::is_some)
    }

    /// Ask the worker to read the calendar files, if any is set.
    pub(super) fn request_agenda(&mut self) {
        if !self.calendar_file_set() {
            return;
        }
        if let Err(error) = self.ensure_agenda_worker() {
            eprintln!("hexway: the calendar could not be read: {error}");
            return;
        }
        let Some((now, _)) = local_moment() else {
            return;
        };
        let paths = self.calendar_slots();
        let calendar = &mut self.calendar;
        calendar.asked += 1;
        calendar.asked_paths = Some(paths.clone());
        let request = agenda_worker::AgendaRequest {
            generation: calendar.asked,
            paths,
            today: now.today,
            zone_epoch: calendar.zone_epoch,
            browse: calendar.browse_wanted,
            own_folders: hexway_folders(),
        };
        if let Some(agenda) = &self.workers.agenda {
            agenda.worker.request(request);
        }
    }

    /// Take the worker's newest answer.
    pub(super) fn drain_agenda(&mut self) {
        let Some(agenda) = &self.workers.agenda else {
            return;
        };
        let newest = take_outcomes(&agenda.outcomes)
            .into_iter()
            .max_by_key(|outcome| outcome.generation);
        let Some(outcome) = newest.filter(|outcome| outcome.generation > self.calendar.held) else {
            return;
        };
        let calendar = &mut self.calendar;
        calendar.held = outcome.generation;
        calendar.held_paths = Some(outcome.paths);
        calendar.merged = Rc::new(outcome.merged);
        calendar.window = outcome.window;
        calendar.browse = outcome.browse.map(|(range, merged)| (range, Rc::new(merged)));
        calendar.slots = outcome.slots;
        self.schedule_agenda_retry();
        self.calendar_changed();
    }

    /// The panel shows a month past the agenda's window, or no longer does:
    /// ask for that range, or let it go.
    pub(super) fn want_browse(&mut self, range: Option<Window>) {
        if self.calendar.browse_wanted == range {
            return;
        }
        self.calendar.browse_wanted = range;
        match range {
            Some(_) => self.request_agenda(),
            None => self.calendar.browse = None,
        }
    }

    /// The agenda, the day or the region changed: what shows it follows.
    pub(super) fn calendar_changed(&mut self) {
        self.refresh_status_panel();
        self.refresh_next_events();
        self.refresh_settings_calendar();
    }

    /// Windows said the clock, the zone or the region changed.
    pub(super) fn on_time_changed(&mut self) {
        self.calendar.time_changed(regional_format());
        self.calendar_moment_ticked();
        self.calendar_changed();
    }

    /// The clock ticked: a new day or a new offset reads the agenda for it
    /// again where it shows; a new minute moves the countdowns, the next
    /// event and the world clocks; either moves the clock's card while it
    /// shows.
    pub(super) fn calendar_moment_ticked(&mut self) {
        let Some((now, offset)) = local_moment() else {
            return;
        };
        let change = self.calendar.moment_ticked(Moment {
            today: now.today,
            minute: now.second / 60,
            offset,
        });
        if change.first {
            self.sync_agenda_watch();
        }
        if (change.day_turned || change.zone_moved || change.first) && self.agenda_shown() {
            self.request_agenda();
        }
        if change.minute_moved {
            self.refresh_world_clocks();
        }
        if change.moves_clock_card() {
            self.refresh_clock_card();
        }
        if change.day_turned || change.zone_moved {
            self.calendar_changed();
            return;
        }
        self.tick_status_panel(now);
        if change.minute_moved {
            self.refresh_next_events();
        }
    }

    /// The settings changed: the calendar files, the next event's setting or
    /// the world clocks may have.
    pub(super) fn after_status_settings(&mut self) {
        let paths = self.calendar_slots();
        if self.calendar.asked_paths.as_ref() != Some(&paths) && self.agenda_shown() {
            self.request_agenda();
        }
        self.sync_agenda_watch();
        self.refresh_world_clocks();
        self.calendar_changed();
    }

    /// Whether the agenda shows anywhere now: the panel, when it shows the
    /// agenda, or the bar's next event.
    pub(super) fn agenda_shown(&self) -> bool {
        (self.status_flyout.visible && self.settings.effective.calendar_agenda) || self.next_event_wanted()
    }
}
