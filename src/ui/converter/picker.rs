//! The unit picker as data: the sheet that opens over the right column from
//! the unit button of a side, listing the kind's units under their browsing
//! group headers. It holds the lines, the unit highlighted (a header never
//! takes the highlight), how the list scrolls and the type-to-jump letters.
//! The sheet is as tall as its lines and the window allow, from 52 DIPs down
//! to 8 above the window's foot.

// -- Crate Imports --
use super::model::Side;
use super::page::PageLayout;
use super::picker_jump::Jump;
use crate::locale::TextKey;
use crate::render::{LogicalRect, LogicalSize};
use crate::ui::start::converter_core::{CategoryRef, UnitRef, units_of};

/// How far in from the page's left the sheet starts, and where it starts
/// down; its right edge is the page's and its foot keeps `SHEET_FOOT` clear of
/// the window's.
const SHEET_INSET: f32 = 76.0;
const SHEET_TOP: f32 = 52.0;
const SHEET_FOOT: f32 = 8.0;
/// The room between the sheet's edge and its lines.
pub(super) const SHEET_PADDING: f32 = 2.0;
/// The height of a unit's line and of a group's header.
pub(super) const UNIT_HEIGHT: f32 = 28.0;
const HEADER_HEIGHT: f32 = 24.0;
/// How far one wheel notch scrolls: two units.
const NOTCH: f32 = UNIT_HEIGHT * 2.0;

/// One line of the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PickerLine {
    Header(TextKey),
    Unit(UnitRef),
}

/// A line and where it sits in the list, from its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PlacedLine {
    pub(super) line: PickerLine,
    pub(super) top: f32,
    pub(super) bottom: f32,
}

/// How the next frame scrolls to the highlighted unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reveal {
    /// The sheet just opened: the unit goes to the middle.
    Centre,
    /// The highlight moved: the least movement that shows it, with its
    /// group's header when that is the line scrolled back to.
    Near,
}

/// The picker, while it is open.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct Picker {
    side: Side,
    lines: Vec<PickerLine>,
    /// The place of the highlighted unit among the lines.
    highlighted: usize,
    scroll: f32,
    limit: f32,
    /// The height of the list as last drawn, which a page moves by.
    room: f32,
    reveal: Option<Reveal>,
    pub(super) jump: Jump,
}

/// How the highlight travels on Home, End, Page Up and Page Down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Travel {
    First,
    Last,
    /// This many pages on, back when negative.
    Page(isize),
}

/// The sheet's bounds in a window of `size` holding lines `content` tall.
pub(super) fn sheet_rect(size: LogicalSize, content: f32) -> LogicalRect {
    let page = PageLayout::of(size);
    let room = (size.height - SHEET_TOP - SHEET_FOOT).max(0.0);
    let tall = (content + SHEET_PADDING * 2.0).min(room);
    LogicalRect { left: page.left + SHEET_INSET, top: SHEET_TOP, right: page.right, bottom: SHEET_TOP + tall }
}

impl Picker {
    /// The picker of `side` over the units of `category`, opening on `current`.
    pub(super) fn open(side: Side, category: CategoryRef, current: UnitRef) -> Picker {
        let mut lines = Vec::new();
        let mut group: Option<TextKey> = None;
        let units = units_of(category);
        // A kind with one group has no headers.
        let first = units.first().map(|unit| unit.group_name());
        let grouped = units.iter().any(|unit| Some(unit.group_name()) != first);
        for unit in units {
            let name = unit.group_name();
            if grouped && group != Some(name) {
                lines.push(PickerLine::Header(name));
                group = Some(name);
            }
            lines.push(PickerLine::Unit(unit));
        }
        let highlighted = lines
            .iter()
            .position(|line| *line == PickerLine::Unit(current))
            .or_else(|| lines.iter().position(|line| matches!(line, PickerLine::Unit(_))));
        Picker {
            side,
            highlighted: highlighted.unwrap_or(0),
            lines,
            scroll: 0.0,
            limit: 0.0,
            room: 0.0,
            reveal: Some(Reveal::Centre),
            jump: Jump::default(),
        }
    }

    pub(super) fn side(&self) -> Side {
        self.side
    }

    pub(super) fn lines(&self) -> &[PickerLine] {
        &self.lines
    }

    /// The unit highlighted.
    pub(super) fn highlighted(&self) -> Option<UnitRef> {
        match self.lines.get(self.highlighted) {
            Some(PickerLine::Unit(unit)) => Some(*unit),
            _ => None,
        }
    }

    /// Every unit listed, in the sheet's order.
    pub(super) fn units(&self) -> Vec<UnitRef> {
        self.lines
            .iter()
            .filter_map(|line| match line {
                PickerLine::Unit(unit) => Some(*unit),
                PickerLine::Header(_) => None,
            })
            .collect()
    }

    /// The lines from the list's top.
    pub(super) fn placed(&self) -> Vec<PlacedLine> {
        let mut top = 0.0;
        self.lines
            .iter()
            .map(|&line| {
                let bottom = top + if matches!(line, PickerLine::Header(_)) { HEADER_HEIGHT } else { UNIT_HEIGHT };
                let placed = PlacedLine { line, top, bottom };
                top = bottom;
                placed
            })
            .collect()
    }

    /// The places of the units among the lines, headers left out.
    fn places(&self) -> Vec<usize> {
        (0..self.lines.len()).filter(|&at| matches!(self.lines[at], PickerLine::Unit(_))).collect()
    }

    /// Move the highlight `step` units, round the ends. Reports whether it moved.
    pub(super) fn step(&mut self, step: isize) -> bool {
        let places = self.places();
        let Some(now) = places.iter().position(|&at| at == self.highlighted) else {
            return false;
        };
        let next = places[(now as isize + step).rem_euclid(places.len() as isize) as usize];
        self.highlight(next)
    }

    /// Move the highlight as `motion` says, stopping at the ends. Reports
    /// whether it moved.
    pub(super) fn travel(&mut self, motion: Travel) -> bool {
        let places = self.places();
        let Some(now) = places.iter().position(|&at| at == self.highlighted) else {
            return false;
        };
        let last = places.len() as isize - 1;
        let page = ((self.room / UNIT_HEIGHT).floor() as isize).max(1);
        let next = match motion {
            Travel::First => 0,
            Travel::Last => last,
            Travel::Page(pages) => (now as isize + pages * page).clamp(0, last),
        };
        self.highlight(places[next as usize])
    }

    /// Highlight `unit`. Reports whether the highlight moved.
    pub(super) fn highlight_unit(&mut self, unit: UnitRef) -> bool {
        match self.lines.iter().position(|line| *line == PickerLine::Unit(unit)) {
            Some(at) => self.highlight(at),
            None => false,
        }
    }

    fn highlight(&mut self, at: usize) -> bool {
        let moved = at != self.highlighted;
        self.highlighted = at;
        self.reveal = Some(Reveal::Near);
        moved
    }

    /// Scroll by `notches` wheel notches, down when positive. Reports
    /// whether the list moved.
    pub(super) fn scroll_by(&mut self, notches: f32) -> bool {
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

    /// Keep what a frame settled: where the list is scrolled, how far it can
    /// go and how much of it shows at once.
    pub(super) fn settle(&mut self, scroll: f32, limit: f32, room: f32) {
        self.scroll = scroll;
        self.limit = limit;
        self.room = room;
        self.reveal = None;
    }

    /// Where the list scrolls to at a frame with `room` for it, and how far
    /// it can go, the highlight brought into view as asked.
    pub(super) fn settled(&self, placed: &[PlacedLine], room: f32) -> (f32, f32) {
        let limit = (placed.last().map_or(0.0, |last| last.bottom) - room).max(0.0);
        let shown = placed.get(self.highlighted);
        let scroll = match (self.reveal, shown) {
            (Some(Reveal::Centre), Some(unit)) => (unit.top + unit.bottom - room) / 2.0,
            (Some(Reveal::Near), Some(unit)) => {
                let header = placed[..self.highlighted].last().filter(|above| matches!(above.line, PickerLine::Header(_)));
                if unit.top < self.scroll {
                    header.map_or(unit.top, |above| above.top).min(unit.top)
                } else if unit.bottom > self.scroll + room {
                    unit.bottom - room
                } else {
                    self.scroll
                }
            }
            _ => self.scroll,
        };
        (scroll.clamp(0.0, limit), limit)
    }
}
