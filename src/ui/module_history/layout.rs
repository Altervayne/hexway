//! Where the history window's parts sit, in window DIPs, under the title
//! bar: the rail of filters down the left (192 wide, its rows 176 across and
//! 36 high, Favourites 32 under Colours, its links of 28 at its foot) with a
//! hairline for an edge, then
//! to its right a strip of 44 holding the search box, the sort and, where the
//! filter has a grid, the view toggle, a hairline, and the list of group
//! headers (24) and rows (56) or lines of cells (`grid`) that scrolls, with a
//! foot of 28 under it when the history was cut at its count. The window opens
//! at 880 by 600 and sizes down to 640 by 440.

// -- Crate Imports --
use super::draw_format::FORMAT_WIDTH;
use super::grid::{LAST_LINE, LINE};
use super::model::{HistoryFilter, Section};
use super::rail::rail_without;
use crate::config::ModuleSet;
use crate::render::{LogicalRect, LogicalSize};
use crate::ui::converter::thumb_span;
use crate::ui::status::RowBoxes;

/// The size the window opens at, and the smallest it sizes to.
pub const MODULES_HISTORY_SIZE: LogicalSize = LogicalSize { width: 880.0, height: 600.0 };
pub const MODULES_HISTORY_MINIMUM_SIZE: LogicalSize = LogicalSize { width: 640.0, height: 440.0 };

/// The rail's width, and the room round its rows.
const RAIL_WIDTH: f32 = 192.0;
const RAIL_PADDING: f32 = 8.0;
const RAIL_ITEM: f32 = 36.0;
const RAIL_CHILD: f32 = 32.0;
/// The rail's links under the filters, and the room between them.
pub(super) const RAIL_LINK: f32 = 28.0;
const RAIL_LINK_GAP: f32 = 4.0;
/// The strip's height, the search box's, and its width between its least and
/// its most; the sort's link and the room at the strip's sides and between.
const STRIP: f32 = 44.0;
const SEARCH_HEIGHT: f32 = 30.0;
const SEARCH_LEAST: f32 = 168.0;
/// The search box's least beside the docked column, and the widest the sort's
/// link grows to in any language.
const SEARCH_BESIDE: f32 = 128.0;
const SORT_LINK_MOST: f32 = 100.0;
const SEARCH_MOST: f32 = 300.0;
const LINK_HEIGHT: f32 = 24.0;
/// The view toggle: two segments of 32 in a track of 28 with 2 round them.
const TOGGLE_WIDTH: f32 = 70.0;
const TOGGLE_HEIGHT: f32 = 28.0;
const STRIP_SIDE: f32 = 12.0;
const STRIP_GAP: f32 = 8.0;
/// A group's header, and the foot under a cut list.
pub(super) const HEADER: f32 = 24.0;
const FOOT: f32 = 28.0;
/// The scroll thumb's width and its inset from the list's right edge, and
/// the width of the track it is taken and paged in.
const THUMB_WIDTH: f32 = 4.0;
const THUMB_INSET: f32 = 2.0;
pub(super) const TRACK_WIDTH: f32 = 12.0;

/// The width of the main area of a window `width` wide.
pub(super) fn main_width(width: f32) -> f32 {
    (width - (RAIL_WIDTH + 1.0)).max(0.0)
}

/// The width of the window whose main area is `main` wide.
pub(super) fn window_width(main: f32) -> f32 {
    main + RAIL_WIDTH + 1.0
}

/// A rect from its edges.
pub(super) fn rect(left: f32, top: f32, right: f32, bottom: f32) -> LogicalRect {
    LogicalRect { left, top, right, bottom }
}

/// The window's regions below its title bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct Frame {
    /// The rail's column, its edge hairline inside its right side.
    pub(in crate::ui) rail: LogicalRect,
    /// Everything right of the rail.
    pub(in crate::ui) main: LogicalRect,
    pub(in crate::ui) strip: LogicalRect,
    /// Where the list shows.
    pub(in crate::ui) list: LogicalRect,
    pub(in crate::ui) foot: Option<LogicalRect>,
    /// The docked column (Colours' or the sheet's), which the list ends before.
    pub(in crate::ui) dock: Option<LogicalRect>,
    /// The least the search box takes of the strip.
    search_least: f32,
    /// The modules not added, whose filters the rail leaves out.
    pub(super) not_added: ModuleSet,
}

/// Whether a list `list_width` wide holds the strip's controls whole beside
/// the docked column: the search box at its narrowest, the copy format and
/// the sort's link at its widest, with their room. Narrower, the strip
/// runs the whole main area and the column starts under it.
pub(super) fn strip_beside(list_width: f32) -> bool {
    list_width >= 2.0 * STRIP_SIDE + SEARCH_BESIDE + STRIP_GAP + FORMAT_WIDTH + STRIP_GAP + SORT_LINK_MOST
}

impl Frame {
    /// The regions of a window of `size` whose title bar is `title` high,
    /// with a foot while `cut`.
    pub(in crate::ui) fn of(size: LogicalSize, title: f32, cut: bool) -> Frame {
        let rail = rect(0.0, title, (RAIL_WIDTH + 1.0).min(size.width), size.height);
        let main = rect(rail.right, title, size.width.max(rail.right), size.height);
        let strip = LogicalRect { bottom: main.top + STRIP, ..main };
        let foot_top = (size.height - FOOT).max(strip.bottom + 1.0);
        let list = LogicalRect { top: strip.bottom + 1.0, bottom: if cut { foot_top } else { size.height }, ..main };
        let foot = cut.then_some(LogicalRect { top: foot_top, ..main });
        Frame { rail, main, strip, list, foot, dock: None, search_least: SEARCH_LEAST, not_added: ModuleSet::NONE }
    }

    /// This frame with a column `width` wide (the Colours view's, or the
    /// detail sheet's) docked at the main area's right, its hairline between
    /// it and the list, when there is a width; the list is what is left of
    /// it. Where the list is wide enough for the strip (`strip_beside`) the
    /// column runs the full height and the strip sits over the list only;
    /// else the strip spans the main area and the column starts under it.
    pub(in crate::ui) fn docked(self, width: Option<f32>) -> Frame {
        let Some(width) = width else {
            return self;
        };
        let beside = strip_beside(self.main.width() - width - 1.0);
        let top = if beside { self.main.top } else { self.strip.bottom + 1.0 };
        let dock = rect(self.main.right - width, top, self.main.right, self.main.bottom);
        let strip = if beside { LogicalRect { right: dock.left - 1.0, ..self.strip } } else { self.strip };
        let search_least = if beside { SEARCH_BESIDE } else { self.search_least };
        Frame { strip, list: LogicalRect { right: dock.left - 1.0, ..self.list }, dock: Some(dock), search_least, ..self }
    }

    /// The hairline between the list and the docked column.
    pub(in crate::ui) fn dock_rule(&self) -> Option<LogicalRect> {
        self.dock.map(|dock| rect(dock.left - 1.0, dock.top, dock.left, dock.bottom))
    }

    /// The hairline under the strip, 12 in from each side.
    pub(in crate::ui) fn strip_rule(&self) -> LogicalRect {
        rect(self.main.left + STRIP_SIDE, self.strip.bottom, self.strip.right - STRIP_SIDE, self.strip.bottom + 1.0)
    }

    /// The rail's rows, each filter with its place, whole across the rail
    /// inside its padding.
    pub(in crate::ui) fn rail_items(&self) -> Vec<(HistoryFilter, LogicalRect)> {
        let mut top = self.rail.top + RAIL_PADDING;
        rail_without(self.not_added)
            .map(|filter| {
                let height = if filter == HistoryFilter::Favourites { RAIL_CHILD } else { RAIL_ITEM };
                let place = rect(RAIL_PADDING, top, RAIL_WIDTH - RAIL_PADDING, top + height);
                top += height;
                (filter, place)
            })
            .collect()
    }

    /// The rail's links under the filters: Clear history at its foot, `clear`
    /// high (its link, or its confirm), and over it Remove missing while
    /// `missing`, where it keeps clear of the last filter.
    pub(in crate::ui) fn rail_links(&self, missing: bool, clear: f32) -> (Option<LogicalRect>, LogicalRect) {
        let (left, right, bottom) = (RAIL_PADDING, RAIL_WIDTH - RAIL_PADDING, self.rail.bottom - RAIL_PADDING);
        let clear = rect(left, bottom - clear, right, bottom);
        let last = self.rail_items().last().map_or(self.rail.top, |(_, place)| place.bottom);
        let above = rect(left, clear.top - RAIL_LINK_GAP - RAIL_LINK, right, clear.top - RAIL_LINK_GAP);
        (Some(above).filter(|link| missing && link.top >= last + RAIL_PADDING), clear)
    }

    /// The search box, the sort's link and, while `toggle`, the view toggle
    /// at the strip's right with the link left of it, the link `sort_width`
    /// wide, the box taking what they leave between its least and its most.
    pub(in crate::ui) fn strip_parts(&self, sort_width: f32, toggle: bool) -> (LogicalRect, LogicalRect, Option<LogicalRect>) {
        let right = self.strip.right - STRIP_SIDE;
        let toggle_top = self.strip.top + (STRIP - TOGGLE_HEIGHT) / 2.0;
        let toggle = toggle.then(|| rect(right - TOGGLE_WIDTH, toggle_top, right, toggle_top + TOGGLE_HEIGHT));
        let link_top = self.strip.top + (STRIP - LINK_HEIGHT) / 2.0;
        let link_right = toggle.map_or(right, |toggle| toggle.left - STRIP_GAP);
        let link = rect(link_right - sort_width, link_top, link_right, link_top + LINK_HEIGHT);
        let left = self.main.left + STRIP_SIDE;
        let room = (link.left - STRIP_GAP - left).clamp(self.search_least, SEARCH_MOST);
        let top = self.strip.top + (STRIP - SEARCH_HEIGHT) / 2.0;
        (rect(left, top, left + room, top + SEARCH_HEIGHT), link, toggle)
    }

    /// The link that empties the selection, `width` wide at the strip's
    /// right, and the room to its left the count of the selection has.
    pub(in crate::ui) fn selection_parts(&self, width: f32) -> (LogicalRect, LogicalRect) {
        let top = self.strip.top + (STRIP - LINK_HEIGHT) / 2.0;
        let right = self.strip.right - STRIP_SIDE;
        let link = rect(right - width, top, right, top + LINK_HEIGHT);
        let count = rect(self.main.left + STRIP_SIDE + 4.0, self.strip.top, link.left - STRIP_GAP, self.strip.bottom);
        (count, link)
    }

    /// The track the scroll thumb runs in, at the list's right edge.
    pub(in crate::ui) fn track(&self) -> LogicalRect {
        LogicalRect { left: self.list.right - TRACK_WIDTH, ..self.list }
    }

    /// The scroll thumb for a list of `content` high seen through `scroll`,
    /// none while it all shows.
    pub(in crate::ui) fn thumb(&self, content: f32, scroll: f32) -> Option<LogicalRect> {
        let room = self.list.height();
        let (top, length) = thumb_span(room, scroll, content - room)?;
        let right = self.list.right - THUMB_INSET;
        Some(rect(right - THUMB_WIDTH, self.list.top + top, right, self.list.top + top + length))
    }
}

/// A line of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Line {
    /// The header of a section, by its place.
    Header(usize),
    /// An entry, by its place in the model.
    Row(usize),
    /// `count` cells of a grid, from the `first` entry of a section.
    Cells { section: usize, first: usize, count: usize },
}

/// A line and where it sits in the list's own coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct Placed {
    pub(in crate::ui) top: f32,
    pub(in crate::ui) height: f32,
    pub(in crate::ui) line: Line,
}

impl Placed {
    pub(in crate::ui) fn bottom(&self) -> f32 {
        self.top + self.height
    }
}

/// The lines of `sections` one under another, and the height they make: a
/// row to each entry, or lines of `columns` cells when the list is a grid.
pub(in crate::ui) fn place_lines(sections: &[Section], columns: Option<usize>) -> (Vec<Placed>, f32) {
    let mut placed = Vec::new();
    let mut top = 0.0;
    for (index, section) in sections.iter().enumerate() {
        if section.group.is_some() {
            placed.push(Placed { top, height: HEADER, line: Line::Header(index) });
            top += HEADER;
        }
        let Some(columns) = columns.map(|columns| columns.max(1)) else {
            for place in &section.items {
                placed.push(Placed { top, height: RowBoxes::HEIGHT, line: Line::Row(*place) });
                top += RowBoxes::HEIGHT;
            }
            continue;
        };
        let total = section.items.len();
        for first in (0..total).step_by(columns) {
            let count = columns.min(total - first);
            let height = if first + count >= total { LAST_LINE } else { LINE };
            placed.push(Placed { top, height, line: Line::Cells { section: index, first, count } });
            top += height;
        }
    }
    (placed, top)
}

/// The lines that show in a list `height` high scrolled by `scroll`.
pub(in crate::ui) fn visible(placed: &[Placed], scroll: f32, height: f32) -> &[Placed] {
    let first = placed.partition_point(|line| line.bottom() <= scroll);
    let end = placed.partition_point(|line| line.top < scroll + height);
    &placed[first..end.max(first)]
}

/// The scroll that shows a line at `top` and `height` whole in a list
/// `viewport` high: `scroll` when it does already.
pub(in crate::ui) fn scroll_to_show(line: (f32, f32), scroll: f32, viewport: f32) -> f32 {
    let (top, height) = line;
    if top < scroll {
        top
    } else if top + height > scroll + viewport {
        top + height - viewport
    } else {
        scroll
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Frame, Line, MODULES_HISTORY_MINIMUM_SIZE, MODULES_HISTORY_SIZE, place_lines, scroll_to_show, visible};
    use crate::render::LogicalSize;
    use crate::ui::module_history::model::{DayGroup, HistoryFilter, Section};

    fn section(group: Option<DayGroup>, items: &[usize]) -> Section {
        Section { group, date: None, items: items.to_vec() }
    }

    #[test]
    fn the_window_at_880_by_600_has_a_192_rail_a_44_strip_and_a_list_under_the_hairline() {
        let frame = Frame::of(MODULES_HISTORY_SIZE, 40.0, false);
        assert_eq!((frame.rail.left, frame.rail.right, frame.rail.top), (0.0, 193.0, 40.0));
        assert_eq!((frame.main.left, frame.main.right), (193.0, 880.0));
        assert_eq!((frame.strip.top, frame.strip.bottom), (40.0, 84.0));
        assert_eq!((frame.list.top, frame.list.bottom), (85.0, 600.0));
        assert_eq!(frame.strip_rule().left, 205.0, "12 in from the strip's side");
        let items = frame.rail_items();
        assert_eq!(items.len(), 7);
        assert_eq!((items[0].1.left, items[0].1.right, items[0].1.top, items[0].1.bottom), (8.0, 184.0, 48.0, 84.0));
        let favourites = items.iter().find(|(filter, _)| *filter == HistoryFilter::Favourites).expect("favourites").1;
        assert_eq!(favourites.height(), 32.0, "a child row is 32");
        assert!(items.iter().all(|(_, place)| place.bottom <= frame.rail.bottom), "every filter fits at 440 too");
    }

    #[test]
    fn a_cut_list_leaves_28_for_its_foot_and_the_rail_fits_the_smallest_window() {
        let frame = Frame::of(MODULES_HISTORY_MINIMUM_SIZE, 40.0, true);
        let foot = frame.foot.expect("a foot");
        assert_eq!((foot.top, foot.bottom, frame.list.bottom), (412.0, 440.0, 412.0));
        let last = frame.rail_items().last().expect("rows").1;
        assert!(last.bottom <= 440.0, "{last:?}");
    }

    #[test]
    fn the_rail_s_links_sit_at_its_foot_and_remove_missing_shows_only_where_it_clears_the_filters() {
        let frame = Frame::of(MODULES_HISTORY_SIZE, 40.0, false);
        let (missing, clear) = frame.rail_links(true, 28.0);
        assert_eq!((clear.left, clear.right, clear.bottom, clear.height()), (8.0, 184.0, 592.0, 28.0));
        assert_eq!(missing.map(|link| (link.bottom, link.height())), Some((clear.top - 4.0, 28.0)));
        assert_eq!(frame.rail_links(false, 28.0).0, None, "no missing file, no link");
        let small = Frame::of(MODULES_HISTORY_MINIMUM_SIZE, 40.0, false);
        let last = small.rail_items().last().expect("rows").1.bottom;
        let (missing, clear) = small.rail_links(true, 120.0);
        assert!(clear.top >= last + 8.0, "a confirm of 120 fits under the filters at 440");
        assert_eq!(missing, None, "with it open there is no room for the other link");
    }

    #[test]
    fn the_search_box_takes_what_the_sort_leaves_between_168_and_300() {
        let wide = Frame::of(MODULES_HISTORY_SIZE, 40.0, false);
        let (search, sort, toggle) = wide.strip_parts(90.0, false);
        assert_eq!((search.left, search.width(), search.height()), (205.0, 300.0, 30.0));
        assert_eq!((sort.right, sort.height()), (868.0, 24.0));
        assert_eq!(toggle, None);
        let narrow = Frame::of(LogicalSize { width: 440.0, height: 440.0 }, 40.0, false);
        let (search, sort, _) = narrow.strip_parts(90.0, false);
        assert_eq!(search.width(), 168.0, "never under 168");
        assert!(sort.left > 0.0);
    }

    #[test]
    fn the_toggle_takes_the_strips_right_and_the_sort_sits_left_of_it() {
        let frame = Frame::of(MODULES_HISTORY_SIZE, 40.0, false);
        let (search, sort, toggle) = frame.strip_parts(90.0, true);
        let toggle = toggle.expect("a toggle");
        assert_eq!((toggle.right, toggle.width(), toggle.height()), (868.0, 70.0, 28.0));
        assert_eq!(sort.right, toggle.left - 8.0);
        assert!(search.right + 8.0 <= sort.left);
        let (count, link) = frame.selection_parts(80.0);
        assert_eq!((link.right, link.width()), (868.0, 80.0));
        assert!(count.right < link.left && count.left > frame.main.left);
    }

    #[test]
    fn a_grid_stacks_lines_of_cells_with_8_between_them_and_8_under_the_last() {
        let sections = [section(Some(DayGroup::Today), &[0, 1, 2, 3, 4])];
        let (placed, height) = place_lines(&sections, Some(3));
        assert_eq!(placed[1].line, Line::Cells { section: 0, first: 0, count: 3 });
        assert_eq!(placed[2].line, Line::Cells { section: 0, first: 3, count: 2 });
        assert_eq!((placed[1].top, placed[1].height, placed[2].top, placed[2].height), (24.0, 126.0, 150.0, 130.0));
        assert_eq!(height, 280.0);
        let (none, empty) = place_lines(&[], Some(3));
        assert_eq!((none.len(), empty), (0, 0.0));
        let (one, _) = place_lines(&sections, Some(0));
        assert_eq!(one.len(), 6, "no columns still lays one cell to a line, never panics");
    }

    #[test]
    fn lines_stack_headers_of_24_over_rows_of_56_and_only_the_ones_in_view_show() {
        let sections = [section(Some(DayGroup::Today), &[0, 1]), section(Some(DayGroup::Earlier), &[2])];
        let (placed, height) = place_lines(&sections, None);
        assert_eq!(height, 24.0 + 112.0 + 24.0 + 56.0);
        assert_eq!(placed[0].line, Line::Header(0));
        assert_eq!((placed[2].top, placed[2].line), (80.0, Line::Row(1)));
        assert_eq!(visible(&placed, 0.0, 100.0).len(), 3, "a header and two rows start in the first 100");
        assert_eq!(visible(&placed, 24.0, 56.0).len(), 1, "exactly the first row");
        assert_eq!(visible(&placed, 25.0, 56.0).len(), 2, "a sliver of the next");
        assert!(visible(&placed, 1000.0, 100.0).is_empty());
        let (headerless, flat) = place_lines(&[section(None, &[0, 1, 2])], None);
        assert_eq!((headerless.len(), flat), (3, 168.0), "a list with no groups has no headers");
    }

    #[test]
    fn scrolling_to_a_row_shows_it_whole_and_leaves_a_row_in_view_alone() {
        assert_eq!(scroll_to_show((80.0, 56.0), 0.0, 100.0), 36.0);
        assert_eq!(scroll_to_show((80.0, 56.0), 200.0, 100.0), 80.0);
        assert_eq!(scroll_to_show((80.0, 56.0), 60.0, 100.0), 60.0);
    }

    #[test]
    fn the_thumb_shows_only_while_rows_are_out_of_view_and_reaches_the_end() {
        let frame = Frame::of(MODULES_HISTORY_SIZE, 40.0, false);
        assert_eq!(frame.thumb(400.0, 0.0), None);
        let top = frame.thumb(2000.0, 0.0).expect("hidden rows");
        let bottom = frame.thumb(2000.0, 2000.0 - frame.list.height()).expect("hidden rows");
        assert_eq!((top.top, top.right), (frame.list.top, frame.list.right - 2.0));
        assert!((bottom.bottom - frame.list.bottom).abs() < 0.01);
    }
}
