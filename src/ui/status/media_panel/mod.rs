//! The media panel the media controls open: one session large (its art, its
//! title and artist, its player as a chip that switches to the player, its
//! timeline, previous, play and next) and every other session as a row with
//! its own play and pause. The large one is Windows' current session unless
//! a click on another row's title expands that one in place; nothing is
//! pinned, and the bar keeps following Windows. The timeline seeks only when
//! the player allows it; a live stream says so and has none. On a screen too
//! short for every row the panel shows as many as fit under the large
//! session, which always shows whole, and the wheel or Tab scrolls the rest.
//! When the last session ends the panel keeps its size and says nothing is
//! playing.

// Submodules.
#[cfg(test)]
mod copy_budget_tests;
mod draw;
mod input;
#[cfg(test)]
mod input_tests;

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::chrome::PanelFrame;
use super::status_view::{MediaFeed, MediaShown};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::{DpiScale, LogicalRect, LogicalSize};
use crate::ui::bar::StatusImage;
use crate::ui::start::{IconRequest, icon_key};
use crate::ui::widgets::art_key;

/// The panel's width, and the height of its large session.
const WIDTH: f32 = 360.0;
const LARGE: f32 = 224.0;
/// The other sessions' heading and rows.
const HEADING: f32 = 24.0;
const ROW: f32 = 40.0;

/// What the pointer or the keys can land on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    AppChip,
    Timeline,
    Previous,
    Play,
    Next,
    /// Another session's row: expands it in place.
    Row(u64),
    RowPlay(u64),
}

/// The media panel's state.
pub struct MediaPanel {
    feed: MediaFeed,
    /// The session a click expanded, while it lasts.
    expanded: Option<u64>,
    catalog: &'static Catalog,
    style: BarStyle,
    frame: PanelFrame,
    hovered: Option<Target>,
    pressed: Option<Target>,
    keyboard: bool,
    focus: Target,
    /// The timeline dragged, in milliseconds from the start.
    scrub: Option<u64>,
    /// The moment the panel draws, for the timeline.
    now: Instant,
    /// The app chip's width, measured.
    chip_width: f32,
    /// The other sessions' rows that fit the screen, and the first in view.
    rows_in_view: usize,
    first_row: usize,
    wheel_rest: i32,
}

/// A rect from its left, top and size.
fn rect(left: f32, top: f32, width: f32, height: f32) -> LogicalRect {
    LogicalRect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

impl MediaPanel {
    pub fn new(feed: MediaFeed, catalog: &'static Catalog, style: BarStyle, now: Instant) -> MediaPanel {
        MediaPanel {
            feed,
            expanded: None,
            catalog,
            style,
            frame: PanelFrame::default(),
            hovered: None,
            pressed: None,
            keyboard: false,
            focus: Target::Play,
            scrub: None,
            now,
            chip_width: 0.0,
            rows_in_view: usize::MAX,
            first_row: 0,
            wheel_rest: 0,
        }
    }

    /// Take a new feed at `now`. A session expanded that left gives way to
    /// Windows' current one.
    pub fn set_feed(&mut self, feed: MediaFeed, now: Instant) {
        self.feed = feed;
        self.now = now;
        if self.expanded.is_some_and(|token| !self.feed.sessions.iter().any(|session| session.token == token)) {
            self.expanded = None;
        }
        self.clamp_rows();
    }

    /// The moment the panel draws moves on: whether what it shows changed,
    /// the large session's elapsed time while it plays.
    pub fn tick(&mut self, now: Instant) -> bool {
        let before = self.elapsed_text();
        self.now = now;
        self.elapsed_text() != before
    }

    pub fn set_frame(&mut self, frame: PanelFrame) {
        self.frame = frame;
    }

    pub fn frame(&self) -> PanelFrame {
        self.frame.clone()
    }

    /// Show as many other sessions' rows as fit a panel no taller than
    /// `most`; the large session always shows whole.
    pub fn fit_height(&mut self, most: f32) {
        let room = most - self.frame.margins_across() - LARGE - HEADING - 8.0;
        self.rows_in_view = if room < ROW { 0 } else { (room / ROW).floor() as usize };
        self.clamp_rows();
    }

    /// Measure the words that size their own box: the app chip's name.
    pub fn fit_text(&mut self, measure: &dyn Fn(&str, crate::render::TextStyle) -> f32) {
        let name = self.large().map(|large| large.app_name.as_str().to_owned()).unwrap_or_default();
        self.chip_width = measure(&name, crate::render::TextStyle::Caption).ceil();
    }

    /// The window's size: the panel and its shadow's margin.
    pub fn size(&self) -> LogicalSize {
        self.frame.window_size(self.panel_size())
    }

    /// The pictures the panel wants at `scale`: the large session's art and
    /// every session's player icon.
    pub fn wanted_images(&self, scale: DpiScale) -> Vec<StatusImage> {
        let pixels = |side: f32| scale.logical_to_physical(side).max(1) as u32;
        let mut wanted = Vec::new();
        if let Some(art) = self.large().and_then(|large| large.art) {
            wanted.push(StatusImage::Art {
                key: art_key(art, pixels(96.0)),
                art,
                pixels: pixels(96.0),
            });
        }
        for session in &self.feed.sessions {
            if let Some(icon) = &session.icon {
                for side in [16.0, 24.0, 48.0] {
                    wanted.push(StatusImage::Icon(IconRequest {
                        key: icon_key(icon, pixels(side)),
                        of: icon.clone(),
                        pixels: pixels(side),
                    }));
                }
            }
        }
        wanted
    }

    fn panel_size(&self) -> LogicalSize {
        let rows = self.others().len().min(self.rows_in_view);
        let height = if rows == 0 { LARGE } else { LARGE + HEADING + ROW * rows as f32 + 8.0 };
        LogicalSize { width: WIDTH, height }
    }

    /// The other sessions in view, each with its slot from the top.
    fn others_in_view(&self) -> Vec<(usize, &MediaShown)> {
        self.others().into_iter().skip(self.first_row).take(self.rows_in_view).enumerate().collect()
    }

    /// Keep the first row in view inside the rows.
    fn clamp_rows(&mut self) {
        let hidden = self.others().len().saturating_sub(self.rows_in_view);
        self.first_row = self.first_row.min(hidden);
    }

    /// Scroll so the row of `token` is in view.
    fn reveal(&mut self, token: u64) {
        let Some(index) = self.others().iter().position(|session| session.token == token) else {
            return;
        };
        let rows = self.rows_in_view.max(1);
        if index < self.first_row {
            self.first_row = index;
        } else if index >= self.first_row + rows {
            self.first_row = index + 1 - rows;
        }
        self.clamp_rows();
    }

    /// The session shown large.
    fn large(&self) -> Option<&MediaShown> {
        let wanted = self.expanded.or(self.feed.current);
        let sessions = &self.feed.sessions;
        wanted
            .and_then(|token| sessions.iter().find(|session| session.token == token))
            .or_else(|| sessions.first())
    }

    /// The sessions listed as rows: every one but the large.
    fn others(&self) -> Vec<&MediaShown> {
        let large = self.large().map(|large| large.token);
        self.feed.sessions.iter().filter(|session| Some(session.token) != large).collect()
    }

    /// The large session's elapsed time as shown.
    fn elapsed_text(&self) -> Option<String> {
        let large = self.large()?;
        let timeline = large.timeline?;
        timeline.duration?;
        let elapsed = self.scrub.unwrap_or_else(|| timeline.elapsed_at(self.now).as_millis() as u64);
        Some(time_text(elapsed / 1000))
    }

    fn app_chip(&self) -> LogicalRect {
        rect(128.0, 80.0, (16.0 + 4.0 + 6.0 + self.chip_width + 8.0).min(216.0), 24.0)
    }

    fn timeline_band() -> LogicalRect {
        rect(60.0, 128.0, 240.0, 20.0)
    }

    fn transport(&self, target: Target) -> LogicalRect {
        let console = self.style == BarStyle::Console;
        match target {
            Target::Previous => rect(if console { 96.0 } else { 100.0 }, 164.0, 40.0, 40.0),
            Target::Next => rect(if console { 224.0 } else { 220.0 }, 164.0, 40.0, 40.0),
            _ if console => rect(152.0, 160.0, 56.0, 48.0),
            _ => rect(156.0, 160.0, 48.0, 48.0),
        }
    }

    /// The row in slot `slot` from the top of the rows in view.
    fn row(slot: usize) -> LogicalRect {
        rect(0.0, LARGE + HEADING + ROW * slot as f32, WIDTH, ROW)
    }

    fn row_play(slot: usize) -> LogicalRect {
        let row = MediaPanel::row(slot);
        rect(304.0, row.top + 4.0, 32.0, 32.0)
    }
}

/// A position as "1:23" or "1:23:45".
pub(in crate::ui) fn time_text(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::time_text;

    #[test]
    fn a_position_reads_in_minutes_then_hours() {
        assert_eq!(time_text(0), "0:00");
        assert_eq!(time_text(83), "1:23");
        assert_eq!(time_text(5025), "1:23:45");
    }
}
