//! The calendar panel the clock opens: the long date and the time (a click
//! returns to today), world clocks under them, the month always six rows
//! deep with today marked and a dot on each busy day, the year's twelve
//! months on the title's click, and, with a calendar file set, the selected
//! day's agenda in a fixed viewport over a foot naming the file and its age.
//! The panel keeps what the person chose (the month shown, the day selected,
//! the event opened, found again by its key) across the application's new
//! feeds, so a minute's tick or a fresh read never moves them. The month
//! steps only within the years a grid can show.

// Submodules.
mod agenda_draw;
#[cfg(test)]
mod calendar_browse_tests;
#[cfg(test)]
mod calendar_tests;
#[cfg(test)]
mod copy_budget_tests;
mod coverage;
mod draw;
mod event_draw;
mod feed;
mod geometry;
mod grid_draw;
mod input;
mod rows;
mod targets;
mod words;

#[cfg(test)]
pub(super) use calendar_tests::sample_calendar;

// -- Crate Imports --
use super::chrome::PanelFrame;
use crate::calendar::{CivilDate, GRID_DAYS, month_grid};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::LogicalSize;
use geometry::{Geometry, MOST_ROWS};
use rows::{DayRows, EventKey};

pub use feed::{AgendaFeed, AgendaFile, AgendaFileState, CalendarFeed, CalendarNow, WorldClockLine};
pub use words::event_title;
pub(in crate::ui) use words::{header_date, short_date, time_text, world_place};

/// The month view or the year's twelve months.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Month,
    /// The year shown.
    Year(i32),
}

/// What the pointer or the keys can land on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Today,
    Title,
    Previous,
    Next,
    /// A day of the grid, by its place in it.
    Day(usize),
    /// A month of the year view, 1 for January.
    Month(u8),
    /// An event row of the agenda, by its place in the day's rows.
    Event(usize),
    /// The foot's link, or the trouble line's.
    Link,
}

/// The calendar panel's state.
pub struct CalendarPanel {
    feed: CalendarFeed,
    catalog: &'static Catalog,
    style: BarStyle,
    frame: PanelFrame,
    /// The month shown, and the day selected.
    shown: (i32, u8),
    selected: CivilDate,
    view: View,
    /// The event opened in place, by its row and its key, and its detail
    /// lines.
    open: Option<usize>,
    open_key: Option<EventKey>,
    detail_lines: Vec<String>,
    /// The agenda's scroll, in DIPs, and whether the person moved it.
    scroll: f32,
    scrolled: bool,
    rows: usize,
    hovered: Option<Target>,
    pressed: Option<Target>,
    /// Keys moved the focus last: focus rings show.
    keyboard: bool,
    focus: Target,
    /// Wheel movement short of a notch, kept for the next turn.
    wheel_rest: i32,
    /// The shown month's days and which hold anything, and the selected
    /// day's rows: worked out on each change, not each frame.
    days: [CivilDate; GRID_DAYS],
    busy: [bool; GRID_DAYS],
    day_rows: DayRows,
    /// The header's date as it fits beside the time, and the measured widths
    /// of the date and the month's title.
    header: String,
    title_width: f32,
    date_width: f32,
}

impl CalendarPanel {
    /// The panel on today's month, today selected.
    pub fn new(feed: CalendarFeed, catalog: &'static Catalog, style: BarStyle) -> CalendarPanel {
        let today = feed.now.today;
        let mut panel = CalendarPanel {
            catalog,
            style,
            frame: PanelFrame::default(),
            shown: (today.year, today.month),
            selected: today,
            view: View::Month,
            open: None,
            open_key: None,
            detail_lines: Vec::new(),
            scroll: 0.0,
            scrolled: false,
            rows: MOST_ROWS,
            hovered: None,
            pressed: None,
            keyboard: false,
            focus: Target::Day(0),
            wheel_rest: 0,
            days: [today; GRID_DAYS],
            busy: [false; GRID_DAYS],
            day_rows: DayRows::default(),
            header: words::header_date(catalog, today),
            title_width: 0.0,
            date_width: 0.0,
            feed,
        };
        panel.refresh();
        panel.focus = panel.selected_target();
        panel
    }

    /// Take a new feed: a new minute, a new read, new settings. What the
    /// person chose stays; at midnight today's mark moves and the selection
    /// stays where it was put.
    pub fn set_feed(&mut self, feed: CalendarFeed) {
        self.feed = feed;
        self.refresh();
    }

    /// The moment the panel shows.
    pub fn now(&self) -> CalendarNow {
        self.feed.now
    }

    /// Where the panel sits against its bar.
    pub fn set_frame(&mut self, frame: PanelFrame) {
        self.frame = frame;
    }

    pub fn frame(&self) -> PanelFrame {
        self.frame.clone()
    }

    /// Show as many agenda rows as fit a panel no taller than `most`.
    pub fn fit_height(&mut self, most: f32) {
        let most = most - self.frame.margins_across();
        self.rows = Geometry::rows_within(self.feed.week_numbers, self.feed.world.len(), most);
        self.clamp_scroll();
    }

    /// The window's size: the panel and its shadow's margin.
    pub fn size(&self) -> LogicalSize {
        let geometry = self.geometry();
        self.frame.window_size(LogicalSize {
            width: geometry.width,
            height: geometry.height,
        })
    }

    /// Fit the words that need measuring: the header's date and the title,
    /// for their buttons, and an opened event's description, wrapped.
    pub fn fit_text(&mut self, measure: &dyn Fn(&str, crate::render::TextStyle) -> f32) {
        use crate::render::TextStyle;
        let time = if self.feed.seconds { "23:59:59" } else { "23:59" };
        let room = self.geometry().header_line().width() - measure(time, TextStyle::Answer).ceil() - draw::HEADER_GAP;
        let strong = |text: &str| measure(text, TextStyle::BodyStrong);
        self.header = words::header_fitting(self.catalog, self.feed.now.today, room, &strong);
        self.date_width = strong(&self.header);
        self.title_width = measure(&self.title(), TextStyle::BodyStrong);
        let geometry = self.geometry();
        self.detail_lines = match self.open.and_then(|row| self.day_rows.events.get(row)) {
            Some(event) => {
                let width = geometry.right - 28.0;
                let caption = |text: &str| measure(text, TextStyle::Caption);
                let mut lines = vec![event.range.clone()];
                let wrapped = event
                    .description
                    .iter()
                    .flat_map(|paragraph| crate::ui::controls::wrap(&caption, paragraph, width));
                lines.extend(wrapped.take(rows::DESCRIPTION_LINES));
                lines.extend(DayRows::flag_lines(event, self.catalog));
                lines
            }
            None => Vec::new(),
        };
        self.clamp_scroll();
    }

    fn geometry(&self) -> Geometry {
        let agenda = matches!(self.feed.agenda, AgendaFeed::Files { .. });
        Geometry::new(self.feed.week_numbers, self.feed.world.len(), agenda, self.rows)
    }

    fn title(&self) -> String {
        match self.view {
            View::Month => words::month_title(self.catalog, self.shown.0, self.shown.1),
            View::Year(year) => year.to_string(),
        }
    }

    /// The selected day's cell, or the shown month's first when the
    /// selection lies off the grid.
    fn selected_target(&self) -> Target {
        let first = CivilDate::new(self.shown.0, self.shown.1, 1);
        self.days
            .iter()
            .position(|day| *day == self.selected)
            .or_else(|| self.days.iter().position(|day| Some(*day) == first))
            .map_or(Target::Day(0), Target::Day)
    }

    /// Work out the shown month's days and busy marks and the selected day's
    /// rows again.
    fn refresh(&mut self) {
        let first_day = self.feed.weeks.first_day;
        if let Some(days) = month_grid(self.shown.0, self.shown.1, first_day) {
            self.days = days;
        }
        self.busy = self.busy_marks();
        let day_rows = match (&self.feed.agenda, self.agenda_for(self.selected)) {
            (AgendaFeed::NoFile | AgendaFeed::Off, _) => DayRows::default(),
            (_, Some(merged)) => rows::day_rows(merged, self.selected, self.feed.now, self.catalog),
            (_, None) => DayRows::pending(),
        };
        let open = self
            .open_key
            .as_ref()
            .and_then(|key| day_rows.events.iter().position(|row| row.key == *key));
        if open.is_none() {
            self.open_key = None;
            self.detail_lines.clear();
        }
        self.open = open;
        self.day_rows = day_rows;
        self.clamp_scroll();
    }

    /// The agenda's open row and its detail lines, for the heights.
    fn opened(&self) -> Option<(usize, usize)> {
        self.open.map(|row| (row, self.detail_lines.len()))
    }

    /// Keep the scroll inside the content; with today over and the person
    /// not scrolling, show the end, where the next event is named.
    fn clamp_scroll(&mut self) {
        let Some(agenda) = self.geometry().agenda else {
            self.scroll = 0.0;
            return;
        };
        let room = agenda.viewport.height();
        let most = (self.day_rows.content_height(self.opened()) - room).max(0.0);
        if !self.scrolled && self.day_rows.nothing_else.is_some() {
            self.scroll = most;
        }
        self.scroll = self.scroll.clamp(0.0, most);
    }
}
