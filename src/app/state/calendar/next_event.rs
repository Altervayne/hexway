//! The next event on the bar, when the person turned it on: in the ten
//! minutes before a timed event starts, each clock's date line names it, on
//! one line, and goes back to the date once it starts. Tomorrow's first
//! events count late in the evening. Worked out from the agenda held on each
//! tick; a bar repaints only when what it names changes.

// -- Crate Imports --
use super::local_moment;
use crate::app::state::AppState;
use crate::calendar::{MergedAgenda, WallTime};
use crate::ui::{CalendarNow, event_title};

/// How long before an event starts the bar names it.
const AHEAD_SECONDS: i64 = 10 * 60;

/// The title of the timed event in `merged` starting within ten minutes
/// after `now`, on one line, empty when it has none.
pub(super) fn next_event(merged: &MergedAgenda, now: CalendarNow) -> Option<String> {
    let wall = WallTime {
        date: now.today,
        second: now.second,
    }
    .wall_seconds();
    [Some(now.today), now.today.add_days(1)]
        .into_iter()
        .flatten()
        .flat_map(|day| merged.on_day(day))
        .filter(|item| !item.occurrence.all_day)
        .find(|item| {
            let start = item.occurrence.local_start.wall_seconds();
            start > wall && start - wall <= AHEAD_SECONDS
        })
        .map(|item| item.event.summary.one_line())
}

impl AppState {
    /// Whether a bar should name the next event: the setting is on and a
    /// calendar file is set.
    pub(in crate::app::state) fn next_event_wanted(&self) -> bool {
        self.settings.effective.calendar_next_event && self.calendar_file_set()
    }

    /// Give every bar the event it names now, if any.
    pub(in crate::app::state) fn refresh_next_events(&mut self) {
        let named = self.next_event_now();
        for bar in &self.bars {
            if bar.bar.set_next_event(named.clone()) {
                bar.handle.invalidate_all();
            }
        }
    }

    /// The title of the timed event starting within ten minutes, if any.
    fn next_event_now(&self) -> Option<String> {
        if !self.next_event_wanted() {
            return None;
        }
        let (now, _) = local_moment()?;
        let title = next_event(self.calendar.merged(), now)?;
        Some(event_title(self.catalog(), title))
    }
}
