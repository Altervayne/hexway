//! The category rail: where it sits in the window, the lines it lists (the
//! groups and their rows at rest, the search's hits while one runs), how the
//! list scrolls and what it remembers between frames. The list keeps the
//! kind shown, or the hit highlighted, in view, and keeps its header in view
//! with it when there is room.

// -- Crate Imports --
use super::rail_rows::{RailGroup, RailRow, Tool, rail_rows};
use super::rail_search::{Hit, Search};
use crate::render::LogicalRect;
use crate::ui::start::converter_core::CategoryRef;

/// The title bar the column sits under.
pub(super) const TITLE_HEIGHT: f32 = 40.0;
/// The rail's column, left of the unit page.
pub(super) const RAIL_WIDTH: f32 = 152.0;
/// The search box, at the column's top under the title bar.
pub(super) const SEARCH_FIELD: LogicalRect = LogicalRect { left: 8.0, top: 48.0, right: 144.0, bottom: 80.0 };
/// Where a row's words start and how wide they may run, which is what a name
/// has to fit.
pub(super) const NAME_LEFT: f32 = 18.0;
pub(super) const NAME_WIDTH: f32 = 124.0;
/// Where the list starts, and the room kept under its last line.
pub(super) const LIST_TOP: f32 = 84.0;
const BOTTOM_ROOM: f32 = 8.0;
/// The height of a row, of a header and the gap above one, and of a unit hit,
/// which has two lines.
const ROW_HEIGHT: f32 = 28.0;
const HEADER_HEIGHT: f32 = 24.0;
const HEADER_GAP: f32 = 4.0;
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

/// The rail's column in a window `height` tall, under the title bar.
pub(in crate::ui) fn rail_column(height: f32) -> LogicalRect {
    LogicalRect { left: 0.0, top: TITLE_HEIGHT, right: RAIL_WIDTH, bottom: height }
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

    /// Keep what a frame settled: where the list is scrolled and how far it
    /// can go.
    pub(in crate::ui) fn settle(&mut self, scroll: f32, limit: f32) {
        self.scroll = scroll;
        self.limit = limit;
        self.reveal = false;
    }

    /// The lines of the list, from its top: the search's hits while it runs,
    /// else every group and its rows.
    pub(super) fn lines(&self) -> Vec<Placed> {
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
            let kinds = hits.iter().take_while(|hit| matches!(hit, Hit::Category(_))).count();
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
        stack(&lines, |line| match line {
            Line::Hit(at) if matches!(self.search.hits()[at], Hit::Unit(_)) => UNIT_HIT_HEIGHT,
            Line::NoMatch => NO_MATCH_HEIGHT,
            Line::Header(_) => HEADER_HEIGHT,
            _ => ROW_HEIGHT,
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

/// Where `lines` of the given heights sit, a gap above each header but the
/// first.
fn stack(lines: &[Line], height: impl Fn(Line) -> f32) -> Vec<Placed> {
    let mut top = 0.0;
    let mut placed = Vec::with_capacity(lines.len());
    for (at, &line) in lines.iter().enumerate() {
        if at > 0 && matches!(line, Line::Header(_)) {
            top += HEADER_GAP;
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
/// else the kind shown.
pub(super) fn wanted_line(rail: &Rail, shown: CategoryRef) -> Line {
    match rail.search.is_active() {
        true => Line::Hit(rail.search.highlighted()),
        false => Line::Category(shown),
    }
}
