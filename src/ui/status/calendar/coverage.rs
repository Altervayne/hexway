//! Which agenda covers a day: the one read around today, a range read for a
//! month browsed past it, or none yet. A day with none shows its range
//! loading, never "No events", while the panel asks the application for the
//! shown month's range; one range at a time, reaching a little past the grid
//! so the next month over needs no new read. A selected day too far from the
//! shown month to be read with it moves onto that month, so the loading cue
//! always ends.

// -- Crate Imports --
use super::CalendarPanel;
use super::feed::AgendaFeed;
use crate::calendar::{CivilDate, GRID_DAYS, MergedAgenda, Window};

/// How far a browsed range reaches past the grid on each side.
const BROWSE_REACH: i64 = 62;
/// The longest range that takes in a selected day off the grid too.
const MOST_DAYS: i64 = 366;

impl CalendarPanel {
    /// The agenda that covers `day`, if one was read for it.
    pub(super) fn agenda_for(&self, day: CivilDate) -> Option<&MergedAgenda> {
        let AgendaFeed::Files { merged, covers, browse, .. } = &self.feed.agenda else {
            return None;
        };
        if covers.is_some_and(|covers| covers.contains(day)) {
            return Some(merged);
        }
        browse
            .as_ref()
            .filter(|(range, _)| range.contains(day))
            .map(|(_, merged)| merged.as_ref())
    }

    /// Each grid day's dot, from whichever agenda covers it.
    pub(super) fn busy_marks(&self) -> [bool; GRID_DAYS] {
        let mut busy = [false; GRID_DAYS];
        let AgendaFeed::Files { merged, covers, browse, .. } = &self.feed.agenda else {
            return busy;
        };
        let main = merged.busy_days(&self.days);
        let browsed = browse.as_ref().map(|(range, merged)| (*range, merged.busy_days(&self.days)));
        for (index, day) in self.days.iter().enumerate() {
            busy[index] = if covers.is_some_and(|covers| covers.contains(*day)) {
                main[index]
            } else {
                browsed
                    .as_ref()
                    .is_some_and(|(range, marks)| range.contains(*day) && marks[index])
            };
        }
        busy
    }

    /// Whether the selected day can be read: the agenda's window holds it,
    /// or one range takes it in with the shown month.
    fn selection_coverable(&self) -> bool {
        let AgendaFeed::Files { covers: Some(covers), .. } = &self.feed.agenda else {
            return true;
        };
        let (first, last) = (self.days[0].min(self.selected), self.days[GRID_DAYS - 1].max(self.selected));
        covers.contains(self.selected) || last.day_number() - first.day_number() <= MOST_DAYS
    }

    /// After the grid turned: a selected day that cannot be read with the
    /// shown month moves onto it, the same day number as near as the month
    /// has, as paging implies.
    pub(super) fn bring_selection_along(&mut self) {
        if self.selection_coverable() {
            return;
        }
        let (year, month) = self.shown;
        let Some(day) = (1..=self.selected.day).rev().find_map(|day| CivilDate::new(year, month, day)) else {
            return;
        };
        self.selected = day;
        self.open = None;
        self.open_key = None;
        self.scroll = 0.0;
        self.scrolled = false;
        self.refresh();
    }

    /// The range the panel needs read past the agenda's window: the shown
    /// month's grid, and the selected day when it lies off both; `None` when
    /// the window covers them, or before the first read.
    pub fn wanted_range(&self) -> Option<Window> {
        let AgendaFeed::Files {
            covers: Some(covers),
            browse,
            ..
        } = &self.feed.agenda
        else {
            return None;
        };
        let (mut first, mut last) = (self.days[0], self.days[GRID_DAYS - 1]);
        if !covers.contains(self.selected) {
            (first, last) = (first.min(self.selected), last.max(self.selected));
        }
        if covers.contains(first) && covers.contains(last) {
            return None;
        }
        let held = browse.as_ref().map(|(range, _)| *range);
        if let Some(range) = held.filter(|range| range.contains(first) && range.contains(last)) {
            return Some(range);
        }
        Some(Window {
            first: first.add_days(-BROWSE_REACH).unwrap_or(first),
            last: last.add_days(BROWSE_REACH).unwrap_or(last),
        })
    }
}
