//! Every calendar file's instances as one agenda, in local start order, the
//! words of each event held once per file and shared, never copied per
//! instance. The panel asks it what a day holds (all-day events first, then
//! by start), which days of a month have anything, and the next timed event
//! after a day.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::agenda::{AgendaEvent, FileAgenda, Occurrence};
use super::civil::{CivilDate, SECONDS_PER_DAY, WallTime};

/// One instance and its event's words.
#[derive(Clone, Copy, Debug)]
pub struct AgendaItem<'a> {
    pub occurrence: &'a Occurrence,
    pub event: &'a AgendaEvent,
}

/// The instances of every file read, merged.
#[derive(Clone, Debug, Default)]
pub struct MergedAgenda {
    /// Each file's events, by the file's place in the merge.
    events: Vec<Arc<Vec<AgendaEvent>>>,
    /// Each instance with its file's place, in local start order.
    occurrences: Vec<(usize, Occurrence)>,
}

impl MergedAgenda {
    /// The agendas of `files`, merged.
    pub fn merge(files: &[&FileAgenda]) -> MergedAgenda {
        let mut merged = MergedAgenda::default();
        for (file, agenda) in files.iter().enumerate() {
            merged.events.push(Arc::new(agenda.events.clone()));
            merged
                .occurrences
                .extend(agenda.occurrences.iter().map(|occurrence| (file, *occurrence)));
        }
        merged
            .occurrences
            .sort_by_key(|(file, occurrence)| (occurrence.local_start, occurrence.start, *file));
        merged
    }

    fn item<'a>(&'a self, (file, occurrence): &'a (usize, Occurrence)) -> Option<AgendaItem<'a>> {
        let event = self.events.get(*file)?.get(occurrence.event)?;
        Some(AgendaItem { occurrence, event })
    }

    /// What `day` holds: every instance that covers part of it, all-day
    /// instances first, then by start.
    pub fn on_day(&self, day: CivilDate) -> Vec<AgendaItem<'_>> {
        let (start, end) = day_walls(day);
        let mut items: Vec<AgendaItem<'_>> = self
            .occurrences
            .iter()
            .filter(|(_, occurrence)| covers(occurrence, start, end))
            .filter_map(|entry| self.item(entry))
            .collect();
        items.sort_by_key(|item| (!item.occurrence.all_day, item.occurrence.local_start));
        items
    }

    /// Which of `days` hold anything, day by day.
    pub fn busy_days(&self, days: &[CivilDate]) -> Vec<bool> {
        let mut busy = vec![false; days.len()];
        let (Some(first), Some(last)) = (days.first(), days.last()) else {
            return busy;
        };
        let (start, _) = day_walls(*first);
        let (_, end) = day_walls(*last);
        for (_, occurrence) in &self.occurrences {
            if !covers(occurrence, start, end) {
                continue;
            }
            for (index, day) in days.iter().enumerate() {
                let (day_start, day_end) = day_walls(*day);
                busy[index] |= covers(occurrence, day_start, day_end);
            }
        }
        busy
    }

    /// The first timed instance that starts on a day after `day`.
    pub fn next_after(&self, day: CivilDate) -> Option<AgendaItem<'_>> {
        let (_, end) = day_walls(day);
        let from = self
            .occurrences
            .partition_point(|(_, occurrence)| occurrence.local_start.wall_seconds() < end);
        self.occurrences[from..]
            .iter()
            .find(|(_, occurrence)| !occurrence.all_day)
            .and_then(|entry| self.item(entry))
    }
}

/// A day's first local second and the first of the day after, as wall
/// seconds.
fn day_walls(day: CivilDate) -> (i64, i64) {
    let start = WallTime::midnight(day).wall_seconds();
    (start, start + SECONDS_PER_DAY)
}

/// Whether `occurrence` covers part of the local span from `start` to `end`.
/// An instance with no length covers the moment it starts.
fn covers(occurrence: &Occurrence, start: i64, end: i64) -> bool {
    let (first, last) = (
        occurrence.local_start.wall_seconds(),
        occurrence.local_end.wall_seconds(),
    );
    first < end && (last > start || (first == last && first >= start))
}
