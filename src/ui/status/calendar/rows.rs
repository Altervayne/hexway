//! The agenda's rows for the selected day, worked out once per change: each
//! event with its start, whether it is past, under way or still to come, the
//! "Now" or "in 8 min" pill, and its details for when it is opened; then
//! "No events", or "Nothing else today" with the next event. A title or a
//! place shows on one line, line breaks and all; a description keeps its
//! paragraphs for wrapping, less the ones that only draw a rule (a meeting
//! invite's line of underscores). Heights and the scroll follow from the rows, so
//! drawing and the pointer agree.

// -- Crate Imports --
use super::feed::CalendarNow;
use super::geometry::ROW;
use super::words::{
    ALL_DAY, DETAILS, IN_MINUTES, NEXT, NO_EVENTS, NOTHING_ELSE, NOW, RANGE, REPEATS_ONCE, ZONE_UNKNOWN,
    event_title, short_day, time_text,
};
use crate::calendar::{AgendaItem, CivilDate, MergedAgenda, WallTime};
use crate::locale::Catalog;

/// How far ahead the next event gets its "in N min" pill.
const SOON_MINUTES: i64 = 60;
/// A detail line, and the space under an opened event's details.
pub(super) const DETAIL_LINE: f32 = 16.0;
const DETAIL_END: f32 = 8.0;
/// The most description lines an opened event shows.
pub(super) const DESCRIPTION_LINES: usize = 3;
/// "Nothing else today" and the next event under it.
const NOTHING_ELSE_BLOCK: f32 = 52.0;

/// Where an event stands against now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Past,
    UnderWay,
    Upcoming,
}

/// What finds an event's instance again after a fresh read: its `UID`, or
/// its title for one without, and its start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct EventKey {
    name: String,
    start: i64,
}

/// One event's row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct EventRow {
    pub(super) key: EventKey,
    pub(super) title: String,
    /// The start as 24-hour digits; `None` for an all-day event.
    pub(super) time: Option<String>,
    pub(super) tone: Tone,
    pub(super) pill: Option<String>,
    /// The time range and place line an opened event shows first.
    pub(super) range: String,
    /// The description's paragraphs, each on one line.
    pub(super) description: Vec<String>,
    pub(super) zone_unknown: bool,
    /// Its repeat did not read: it shows once.
    pub(super) repeats_once: bool,
}

/// The selected day's rows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct DayRows {
    /// The day lies past what was read, and its range is being read.
    pub(super) pending: bool,
    pub(super) events: Vec<EventRow>,
    /// Today with every event over: the next event's line, if there is one.
    pub(super) nothing_else: Option<Option<String>>,
}

/// Whether `paragraph` only draws a rule: dashes, underscores, equals signs,
/// stars, tildes or box-drawing lines, with spaces.
fn is_rule(paragraph: &str) -> bool {
    paragraph
        .chars()
        .all(|character| "_-=*~".contains(character) || character.is_whitespace() || ('\u{2500}'..='\u{257f}').contains(&character))
}

fn clock_of(wall: WallTime) -> String {
    time_text(wall.hour(), wall.minute())
}

/// The rows `merged` gives `day`, `now` being the moment when `day` is today.
pub(super) fn day_rows(
    merged: &MergedAgenda,
    day: CivilDate,
    now: CalendarNow,
    catalog: &Catalog,
) -> DayRows {
    let is_today = day == now.today;
    let now_wall = now.wall_seconds();
    let items = merged.on_day(day);
    let mut events: Vec<EventRow> = items.iter().map(|item| event_row(item, catalog)).collect();
    if !is_today {
        return DayRows {
            pending: false,
            events,
            nothing_else: None,
        };
    }
    let mut next_marked = false;
    for (row, item) in events.iter_mut().zip(&items) {
        if item.occurrence.all_day {
            continue;
        }
        let (start, end) = (
            item.occurrence.local_start.wall_seconds(),
            item.occurrence.local_end.wall_seconds(),
        );
        row.tone = if end <= now_wall && start < now_wall {
            Tone::Past
        } else if start <= now_wall {
            Tone::UnderWay
        } else {
            Tone::Upcoming
        };
        match row.tone {
            Tone::UnderWay => row.pill = Some(catalog.text(NOW).to_owned()),
            Tone::Upcoming if !next_marked => {
                next_marked = true;
                let minutes = (start - now_wall + 59) / 60;
                if minutes <= SOON_MINUTES {
                    row.pill = Some(catalog.fill(IN_MINUTES, [&minutes.to_string()]));
                }
            }
            _ => {}
        }
    }
    let over = !events.is_empty() && events.iter().all(|row| row.time.is_none() || row.tone == Tone::Past);
    let nothing_else = over.then(|| {
        merged.next_after(day).map(|next| {
            let start = next.occurrence.local_start;
            let title = event_title(catalog, next.event.summary.one_line());
            catalog.fill(NEXT, [&short_day(catalog, start.date), &clock_of(start), &title])
        })
    });
    DayRows {
        pending: false,
        events,
        nothing_else,
    }
}

fn event_row(item: &AgendaItem<'_>, catalog: &Catalog) -> EventRow {
    let occurrence = item.occurrence;
    let event = item.event;
    let time = (!occurrence.all_day).then(|| clock_of(occurrence.local_start));
    let range = if occurrence.all_day {
        catalog.text(ALL_DAY).to_owned()
    } else {
        catalog.fill(RANGE, [&clock_of(occurrence.local_start), &clock_of(occurrence.local_end)])
    };
    let location = event.location.one_line();
    let range = if location.is_empty() {
        range
    } else {
        catalog.fill(DETAILS, [&range, &location])
    };
    let title = event.summary.one_line();
    let name = event.uid.as_ref().map_or_else(|| title.clone(), |uid| uid.as_str().to_owned());
    EventRow {
        key: EventKey {
            name,
            start: occurrence.start,
        },
        title: event_title(catalog, title),
        time,
        tone: Tone::Upcoming,
        pill: None,
        range,
        description: event.description.paragraphs().filter(|paragraph| !is_rule(paragraph)).map(str::to_owned).collect(),
        zone_unknown: event.flags.zone_unknown,
        repeats_once: event.flags.repeat_unread,
    }
}

impl DayRows {
    /// The rows of a day whose range is being read.
    pub(super) fn pending() -> DayRows {
        DayRows {
            pending: true,
            ..DayRows::default()
        }
    }

    /// The line in place of rows on a day with none, once it is known.
    pub(super) fn empty_line(&self, catalog: &Catalog) -> Option<String> {
        (self.events.is_empty() && !self.pending).then(|| catalog.text(NO_EVENTS).to_owned())
    }

    /// "Nothing else today" and the next event's line, when shown.
    pub(super) fn closing_lines(&self, catalog: &Catalog) -> Option<(String, Option<String>)> {
        let next = self.nothing_else.as_ref()?;
        Some((catalog.text(NOTHING_ELSE).to_owned(), next.clone()))
    }

    /// The lines an opened event adds under its description: a zone known
    /// to nothing, a repeat that did not read.
    pub(super) fn flag_lines(event: &EventRow, catalog: &Catalog) -> Vec<String> {
        [(event.zone_unknown, ZONE_UNKNOWN), (event.repeats_once, REPEATS_ONCE)]
            .into_iter()
            .filter(|(flagged, _)| *flagged)
            .map(|(_, key)| catalog.text(key).to_owned())
            .collect()
    }

    /// Each row's top and height in the viewport's content, the open event
    /// taller by its `detail_lines`, then the closing block's top.
    pub(super) fn tops(&self, open: Option<(usize, usize)>) -> (Vec<(f32, f32)>, f32) {
        let mut top = 0.0;
        let mut tops = Vec::with_capacity(self.events.len());
        for index in 0..self.events.len() {
            let height = match open {
                Some((row, lines)) if row == index => ROW + lines as f32 * DETAIL_LINE + DETAIL_END,
                _ => ROW,
            };
            tops.push((top, height));
            top += height;
        }
        if self.events.is_empty() {
            top = ROW;
        }
        (tops, top)
    }

    /// The content's whole height.
    pub(super) fn content_height(&self, open: Option<(usize, usize)>) -> f32 {
        let (_, end) = self.tops(open);
        end + if self.nothing_else.is_some() { NOTHING_ELSE_BLOCK } else { 0.0 }
    }
}
