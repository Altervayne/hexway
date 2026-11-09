//! The category rail: where it sits in the window, the lines it lists (the
//! groups and their rows at rest, the search's hits while one runs), how the
//! list scrolls and what it remembers between frames. The list keeps the
//! kind shown, or the hit highlighted, in view, and keeps its header in view
//! with it when there is room.

// -- Crate Imports --
use super::compact::Metrics;
use super::page::rail_width;
use super::rail_rows::{RailGroup, RailRow, Tool, rail_rows};
use super::rail_search::{Hit, Search};
use crate::render::{LogicalRect, LogicalSize};
use crate::ui::start::converter_core::CategoryRef;

/// The title bar the column sits under.
pub(super) const TITLE_HEIGHT: f32 = 40.0;
/// Where a row's words start and how much room the rail's column keeps to
/// their right, which is what a name has to fit.
pub(super) const NAME_LEFT: f32 = 18.0;
const NAME_RIGHT_ROOM: f32 = 10.0;
/// The room kept under the list's last line.
const BOTTOM_ROOM: f32 = 8.0;
/// The height of a kind found by the search, and of a unit found, which has
/// two lines. Rows and headers at rest take theirs from the window's height.
const KIND_HIT_HEIGHT: f32 = 28.0;
const UNIT_HIT_HEIGHT: f32 = 38.0;
/// What an empty result takes.
const NO_MATCH_HEIGHT: f32 = 36.0;
/// How far one wheel notch scrolls.
const NOTCH: f32 = 56.0;

/// The words over a run of lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Heading {
    Group(RailGroup),
    Categories,
    Units,
}

/// One line of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    Header(Heading),
    Category(CategoryRef),
    Tool(Tool),
    /// A hit of the search, by its place among them.
    Hit(usize),
    NoMatch,
}

/// A line and where it sits in the list, from its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placed {
    pub(super) line: Line,
    pub(super) top: f32,
    pub(super) bottom: f32,
}

/// The rail's column in a window of `size`, left of the unit page and under
/// the title bar.
pub(in crate::ui) fn rail_column(size: LogicalSize) -> LogicalRect {
    LogicalRect { left: 0.0, top: TITLE_HEIGHT, right: rail_width(size.width), bottom: size.height }
}

/// How wide a name may run in a rail `column` wide.
pub(super) fn name_width(column: f32) -> f32 {
    column - NAME_LEFT - NAME_RIGHT_ROOM
}

/// What the rail holds between frames.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct Rail {
    pub(in crate::ui) search: Search,
    scroll: f32,
    /// How far the list scrolls, as of the last frame.
    limit: f32,
    /// The next frame brings the kind shown into view.
    reveal: bool,
}

impl Rail {
    pub(in crate::ui) fn new() -> Rail {
        Rail { search: Search::default(), scroll: 0.0, limit: 0.0, reveal: true }
    }

    /// Bring the kind shown into view at the next frame.
    pub(in crate::ui) fn reveal(&mut self) {
        self.reveal = true;
    }

    /// Back to the top, for a new search.
    pub(in crate::ui) fn scroll_to_top(&mut self) {
        self.scroll = 0.0;
        self.reveal = true;
    }

    /// Scroll by `notches` wheel notches, down when positive. Reports whether
    /// the list moved.
    pub(in crate::ui) fn scroll_by(&mut self, notches: f32) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + notches * NOTCH).clamp(0.0, self.limit);
        self.scroll != before
    }

    /// Where the list is scrolled and how far it can go, as of the last frame.
    pub(super) fn extent(&self) -> (f32, f32) {
        (self.scroll, self.limit)
    }

    /// Scroll to `scroll`, kept within the list. Reports whether it moved.
    pub(super) fn scroll_to(&mut self, scroll: f32) -> bool {
        let before = self.scroll;
        self.scroll = scroll.clamp(0.0, self.limit);
        self.scroll != before
    }

    /// Keep what a frame settled: where the list is scrolled and how far it
    /// can go.
    pub(in crate::ui) fn settle(&mut self, scroll: f32, limit: f32) {
        self.scroll = scroll;
        self.limit = limit;
        self.reveal = false;
    }

    /// The lines of the list, from its top, sized by `metrics`: the search's
    /// hits while it runs, else every group and its rows.
    pub(super) fn lines(&self, metrics: Metrics) -> Vec<Placed> {
        let mut lines: Vec<Line> = Vec::new();
        if !self.search.is_active() {
            for row in rail_rows() {
                lines.push(match row {
                    RailRow::Header(group) => Line::Header(Heading::Group(group)),
                    RailRow::Category(category) => Line::Category(category),
                    RailRow::Tool(tool) => Line::Tool(tool),
                });
            }
        } else if self.search.hits().is_empty() {
            lines.push(Line::NoMatch);
        } else {
            let hits = self.search.hits();
            let kinds = hits.iter().take_while(|hit| !matches!(hit, Hit::Unit(_))).count();
            if kinds > 0 {
                lines.push(Line::Header(Heading::Categories));
            }
            for at in 0..hits.len() {
                if at == kinds {
                    lines.push(Line::Header(Heading::Units));
                }
                lines.push(Line::Hit(at));
            }
        }
        stack(&lines, metrics.header_gap, |line| match line {
            Line::Hit(at) if matches!(self.search.hits()[at], Hit::Unit(_)) => UNIT_HIT_HEIGHT,
            Line::Hit(_) => KIND_HIT_HEIGHT,
            Line::NoMatch => NO_MATCH_HEIGHT,
            Line::Header(_) => metrics.header,
            _ => metrics.row,
        })
    }

    /// Where the list scrolls to at a frame with `room` for it, and how far
    /// it can go. The line `wanted` is brought into view when asked to.
    pub(super) fn settled(&self, placed: &[Placed], wanted: Line, room: f32) -> (f32, f32) {
        let end = placed.last().map_or(0.0, |last| last.bottom) + BOTTOM_ROOM;
        let limit = (end - room).max(0.0);
        let mut scroll = self.scroll;
        if self.reveal
            && let Some(at) = placed.iter().position(|shown| shown.line == wanted)
        {
            let header = placed[..at].iter().rev().find(|shown| matches!(shown.line, Line::Header(_)));
            scroll = revealed(scroll, (placed[at].top, placed[at].bottom), header.map_or(placed[at].top, |header| header.top), room);
        }
        (scroll.clamp(0.0, limit), limit)
    }
}

/// Where `lines` of the given heights sit, a `gap` above each header but the
/// first.
fn stack(lines: &[Line], gap: f32, height: impl Fn(Line) -> f32) -> Vec<Placed> {
    let mut top = 0.0;
    let mut placed = Vec::with_capacity(lines.len());
    for (at, &line) in lines.iter().enumerate() {
        if at > 0 && matches!(line, Line::Header(_)) {
            top += gap;
        }
        let bottom = top + height(line);
        placed.push(Placed { line, top, bottom });
        top = bottom;
    }
    placed
}

/// The scroll that shows `span` in a list `room` tall: `scroll` when it shows
/// already, else the least movement that does, a line above brought in with
/// it when it is the one scrolled back to.
fn revealed(scroll: f32, (top, bottom): (f32, f32), above: f32, room: f32) -> f32 {
    if top < scroll {
        above.min(top)
    } else if bottom + BOTTOM_ROOM > scroll + room {
        bottom + BOTTOM_ROOM - room
    } else {
        scroll
    }
}

/// The line the list keeps in view: the hit highlighted while a search runs,
/// else the page shown.
pub(super) fn wanted_line(rail: &Rail, shown: RailRow) -> Line {
    match (rail.search.is_active(), shown) {
        (true, _) => Line::Hit(rail.search.highlighted()),
        (false, RailRow::Tool(tool)) => Line::Tool(tool),
        (false, RailRow::Category(category)) => Line::Category(category),
        (false, RailRow::Header(group)) => Line::Header(Heading::Group(group)),
    }
}
