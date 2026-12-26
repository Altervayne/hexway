//! Where everything of the panel sits, in the panel's own DIPs: the head with
//! its field and filters, the list at the left, the preview at the right with
//! its buttons at the foot, and the welcome in place of all of it.

// -- Std Imports --
use std::ops::Range;

// -- Crate Imports --
use super::lines::Line;
use crate::render::{LogicalPoint, LogicalRect, LogicalSize};

/// The panel's size where the screen has room for it.
pub const BOARD_SIZE: LogicalSize = LogicalSize { width: 700.0, height: 500.0 };
/// The most room an image's preview has.
pub const PREVIEW_WELL: LogicalSize = LogicalSize { width: PANE_WIDTH - PANE_PADDING * 2.0, height: 184.0 };
/// A row's thumbnail.
pub const THUMB_SIDES: LogicalSize = LogicalSize { width: 40.0, height: 24.0 };

const LIST_WIDTH: f32 = 348.0;
const PANE_WIDTH: f32 = BOARD_SIZE.width - LIST_WIDTH;
pub(super) const PANE_PADDING: f32 = 12.0;

const HEAD_PADDING: f32 = 8.0;
const FIELD_HEIGHT: f32 = 32.0;
/// The room at the field's right for three icons of 28, 4 apart.
const HEAD_ICONS: f32 = 96.0;
const FILTERS_TOP: f32 = 46.0;
const TRACK_HEIGHT: f32 = 28.0;
const TRACK_INSET: f32 = 3.0;
const CELL_PADDING: f32 = 8.0;
const CELL_GAP: f32 = 2.0;
const HEAD: f32 = 81.0;

pub(super) const ROW: f32 = 40.0;
pub(super) const GROUP: f32 = 24.0;
const LIST_TOP: f32 = 2.0;
const LIST_BOTTOM: f32 = 4.0;
/// How far over the panel's edge the rows end, clear of its round corner and of
/// the mark under the logo.
const LIST_FOOT: f32 = 4.0;
pub(super) const ROW_PADDING: f32 = 12.0;

const FACTS: f32 = 16.0;
const PANE_GAP: f32 = 8.0;
const PASTE: f32 = 32.0;
const CELL: f32 = 28.0;
const FOOT_GAP: f32 = 6.0;
/// The paste button over two rows of two cells.
const FOOT: f32 = PASTE + (FOOT_GAP + CELL) * 2.0;
const ICON: f32 = 28.0;
const ICON_GAP: f32 = 4.0;

/// The welcome: its padding, and the widest its words run.
pub(super) const WELCOME_SIDE: f32 = 28.0;
pub(super) const WELCOME_TOP: f32 = 24.0;
const WELCOME_FOOT: f32 = 16.0;
pub(super) const WELCOME_TEXT_WIDTH: f32 = 460.0;
const BUTTON_PADDING: f32 = 12.0;
const BUTTON_GAP: f32 = 8.0;

const THUMB_WIDTH: f32 = 4.0;
const THUMB_LEAST: f32 = 24.0;

/// A panel of `size`, with lines `notice` high under its head.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    pub(super) size: LogicalSize,
    pub(super) notice: f32,
}

pub(super) fn rect(left: f32, top: f32, width: f32, height: f32) -> LogicalRect {
    LogicalRect { left, top, right: left + width, bottom: top + height }
}

pub(super) fn line_height(line: &Line) -> f32 {
    match line {
        Line::Group(_) => GROUP,
        Line::Item(_) => ROW,
    }
}

impl Layout {
    pub(super) fn field(&self) -> LogicalRect {
        rect(HEAD_PADDING, HEAD_PADDING, self.size.width - HEAD_PADDING * 2.0 - HEAD_ICONS, FIELD_HEIGHT)
    }

    /// The filters' track, and a cell for each of the words `widths` wide.
    pub(super) fn filters(&self, widths: &[f32]) -> (LogicalRect, Vec<LogicalRect>) {
        let mut left = HEAD_PADDING + TRACK_INSET;
        let cells: Vec<LogicalRect> = widths
            .iter()
            .map(|width| {
                let cell = rect(left, FILTERS_TOP + TRACK_INSET, width.ceil() + CELL_PADDING * 2.0, TRACK_HEIGHT - TRACK_INSET * 2.0);
                left = cell.right + CELL_GAP;
                cell
            })
            .collect();
        let right = cells.last().map_or(left, |cell| cell.right) + TRACK_INSET;
        (LogicalRect { left: HEAD_PADDING, top: FILTERS_TOP, right, bottom: FILTERS_TOP + TRACK_HEIGHT }, cells)
    }

    /// The line under the head.
    pub(super) fn head_line(&self) -> LogicalRect {
        rect(0.0, HEAD - 1.0, self.size.width, 1.0)
    }

    /// Where the lines under the head lie.
    pub(super) fn notice_area(&self) -> LogicalRect {
        rect(0.0, HEAD, self.size.width, self.notice)
    }

    /// The head's three buttons, from the left.
    pub(super) fn head_icons(&self) -> [LogicalRect; 3] {
        let top = HEAD_PADDING + (FIELD_HEIGHT - ICON) / 2.0;
        let left = self.size.width - HEAD_PADDING - ICON * 3.0 - ICON_GAP * 2.0;
        [0.0, 1.0, 2.0].map(|index| rect(left + (ICON + ICON_GAP) * index, top, ICON, ICON))
    }

    /// What lies under the head and its line.
    pub(super) fn body(&self) -> LogicalRect {
        LogicalRect { left: 0.0, top: HEAD + self.notice, right: self.size.width, bottom: self.size.height }
    }

    /// The list, and the line at its right.
    pub(super) fn list(&self) -> (LogicalRect, LogicalRect) {
        let body = self.body();
        let edge = (body.right - PANE_WIDTH).max(LIST_WIDTH.min(body.right / 2.0));
        (LogicalRect { right: edge - 1.0, ..body }, LogicalRect { left: edge - 1.0, right: edge, ..body })
    }

    /// What shows of the list's rows.
    pub(super) fn rows_seen(&self) -> LogicalRect {
        let (list, _) = self.list();
        LogicalRect { bottom: list.bottom - LIST_FOOT, ..list }
    }

    /// The preview, inside its padding.
    pub(super) fn pane(&self) -> LogicalRect {
        let (body, (_, line)) = (self.body(), self.list());
        LogicalRect {
            left: line.right + PANE_PADDING,
            top: body.top + PANE_PADDING,
            right: body.right - PANE_PADDING,
            bottom: body.bottom - PANE_PADDING,
        }
    }

    /// The line of facts over the preview, and the preview itself.
    pub(super) fn facts_and_view(&self) -> (LogicalRect, LogicalRect) {
        let pane = self.pane();
        let facts = LogicalRect { bottom: pane.top + FACTS, ..pane };
        (facts, LogicalRect { top: facts.bottom + PANE_GAP, bottom: pane.bottom - FOOT - PANE_GAP, ..pane })
    }

    /// The paste button, across the foot.
    pub(super) fn paste(&self) -> LogicalRect {
        let pane = self.pane();
        rect(pane.left, pane.bottom - FOOT, pane.width(), PASTE)
    }

    /// The four cells under it, two by two.
    pub(super) fn cells(&self) -> [LogicalRect; 4] {
        let paste = self.paste();
        let width = (paste.width() - FOOT_GAP) / 2.0;
        [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
            .map(|(across, down)| rect(paste.left + (width + FOOT_GAP) * across, paste.bottom + FOOT_GAP + (CELL + FOOT_GAP) * down, width, CELL))
    }

    /// The welcome's two buttons, whose words are `not_now` and `start` wide,
    /// the second with a key of `key` at its end.
    pub(super) fn welcome_buttons(&self, not_now: f32, (start, key): (f32, f32)) -> [LogicalRect; 2] {
        let (right, top) = (self.size.width - WELCOME_SIDE, self.size.height - WELCOME_FOOT - PASTE);
        let start = start.ceil() + BUTTON_GAP + key + BUTTON_PADDING * 2.0;
        let not_now = not_now.ceil() + BUTTON_PADDING * 2.0;
        [rect(right - start - BUTTON_GAP - not_now, top, not_now, PASTE), rect(right - start, top, start, PASTE)]
    }

    // The list's scrolling.

    /// Where each of `lines` lies under `scroll`.
    pub(super) fn line_rects<'a>(&self, lines: &'a [Line], scroll: f32) -> impl Iterator<Item = LogicalRect> + use<'a> {
        let (list, _) = self.list();
        let mut top = list.top + LIST_TOP - scroll;
        lines.iter().map(move |line| {
            let place = LogicalRect { top, bottom: top + line_height(line), ..list };
            top = place.bottom;
            place
        })
    }

    pub(super) fn most_scroll(&self, lines: &[Line]) -> f32 {
        (content_height(lines) - self.list().0.height()).max(0.0)
    }

    /// The scroll that has the whole of the line at `index` in view, moved
    /// from `scroll` as little as that takes. A group's name comes with its
    /// first item.
    pub(super) fn scroll_to(&self, lines: &[Line], index: usize, scroll: f32) -> f32 {
        let named = index.checked_sub(1).filter(|above| matches!(lines[*above], Line::Group(_)));
        let top: f32 = lines[..named.unwrap_or(index)].iter().map(line_height).sum();
        let bottom: f32 = LIST_TOP + lines[..=index].iter().map(line_height).sum::<f32>() + LIST_BOTTOM;
        let least = bottom - self.list().0.height();
        scroll.max(least).min(top).clamp(0.0, self.most_scroll(lines))
    }

    /// The lines at least partly in view.
    pub(super) fn lines_in_view(&self, lines: &[Line], scroll: f32) -> Range<usize> {
        let (list, _) = self.list();
        let seen = |place: LogicalRect| place.bottom > list.top && place.top < list.bottom;
        let first = self.line_rects(lines, scroll).position(seen).unwrap_or(0);
        let count = self.line_rects(lines, scroll).skip(first).take_while(|place| seen(*place)).count();
        first..first + count
    }

    /// The line `point` is on.
    pub(super) fn line_at(&self, lines: &[Line], scroll: f32, point: LogicalPoint) -> Option<usize> {
        self.list().0.contains(point).then(|| self.line_rects(lines, scroll).position(|place| place.contains(point)))?
    }

    /// The scroll thumb, while some lines are out of view.
    pub(super) fn thumb(&self, lines: &[Line], scroll: f32) -> Option<LogicalRect> {
        let (list, most) = (self.list().0, self.most_scroll(lines));
        if most <= 0.0 {
            return None;
        }
        let length = (list.height() * list.height() / content_height(lines)).max(THUMB_LEAST);
        let top = list.top + (list.height() - length) * scroll / most;
        Some(rect(list.right - THUMB_WIDTH - 2.0, top, THUMB_WIDTH, length))
    }
}

fn content_height(lines: &[Line]) -> f32 {
    LIST_TOP + lines.iter().map(line_height).sum::<f32>() + LIST_BOTTOM
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BOARD_SIZE, GROUP, Layout, ROW};
    use crate::render::LogicalPoint;
    use crate::ui::copy::{BOARD_PINNED, BOARD_RECENT};
    use crate::ui::hexboard::lines::Line;

    const LAYOUT: Layout = Layout { size: BOARD_SIZE, notice: 0.0 };

    fn lines(count: u64) -> Vec<Line> {
        let mut lines = vec![Line::Group(BOARD_PINNED), Line::Item(1), Line::Group(BOARD_RECENT)];
        lines.extend((2..=count).map(Line::Item));
        lines
    }

    #[test]
    fn the_parts_fill_the_panel_without_meeting() {
        let ((list, line), pane, (facts, view)) = (LAYOUT.list(), LAYOUT.pane(), LAYOUT.facts_and_view());
        assert_eq!((list.left, line.right, pane.left, pane.right), (0.0, 348.0, 360.0, 688.0));
        assert_eq!((list.top, list.bottom), (81.0, 500.0));
        assert!(facts.bottom < view.top && view.bottom < LAYOUT.paste().top && LAYOUT.cells()[3].bottom <= pane.bottom);
        assert!(LAYOUT.field().right <= LAYOUT.head_icons()[0].left - 4.0 && LAYOUT.head_icons()[2].right == 692.0);
        let noticed = Layout { notice: 29.0, ..LAYOUT };
        assert_eq!(noticed.body().top - LAYOUT.body().top, 29.0);
        assert_eq!(noticed.paste(), LAYOUT.paste());
    }

    #[test]
    fn a_narrow_screen_keeps_both_halves() {
        let narrow = Layout { size: crate::render::LogicalSize { width: 480.0, height: 300.0 }, notice: 41.0 };
        assert!(narrow.list().0.width() > 200.0 && narrow.pane().width() > 200.0);
    }

    #[test]
    fn a_line_out_of_view_scrolls_in_by_as_little_as_it_takes_and_a_group_shows_its_name() {
        let lines = lines(30);
        let view = LAYOUT.list().0.height();
        assert_eq!(LAYOUT.scroll_to(&lines, 5, 0.0), 0.0);
        let last = LAYOUT.scroll_to(&lines, lines.len() - 1, 0.0);
        assert_eq!(last, LAYOUT.most_scroll(&lines));
        assert_eq!(last, 2.0 + GROUP * 2.0 + ROW * 30.0 + 4.0 - view);
        assert_eq!(LAYOUT.scroll_to(&lines, 3, last), GROUP + ROW, "with its group's name over it");
        assert_eq!(LAYOUT.scroll_to(&lines, 1, last), 0.0);
        assert!(LAYOUT.lines_in_view(&lines, 0.0).contains(&10) && LAYOUT.lines_in_view(&lines, last).end == lines.len());
    }

    #[test]
    fn a_point_is_on_the_line_drawn_there_and_the_thumb_shows_only_while_some_are_out_of_view() {
        let lines = lines(30);
        let at = |y| LAYOUT.line_at(&lines, 10.0, LogicalPoint { x: 100.0, y });
        for (index, place) in LAYOUT.line_rects(&lines, 10.0).enumerate().take(8).skip(1) {
            assert_eq!(at(place.top + 1.0), Some(index));
        }
        assert_eq!((at(80.0), LAYOUT.line_at(&lines, 0.0, LogicalPoint { x: 360.0, y: 120.0 })), (None, None));
        assert!(LAYOUT.thumb(&lines, 0.0).is_some() && LAYOUT.thumb(&lines[..5], 0.0).is_none());
    }
}
