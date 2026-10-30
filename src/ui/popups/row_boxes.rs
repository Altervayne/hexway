//! Where a window list surface's rows sit: each shown row's box in the panel
//! and in the window, and the panel's size round them. A jump list's rows sit
//! in the app's well, 4 DIPs inside its edge, with an 8 DIP gap between the
//! well and the menu's own rows in place of a separator.

// -- Crate Imports --
use super::cards::cards_panel;
use super::flyout::{MARGIN, WindowFlyout};
use super::rows::{BLOCK_GAP, FlyoutRow, PADDING, RowLook, WELL_INSET};
use crate::render::{LogicalRect, LogicalSize};

/// The first and last of the rows the app's well holds: its header and the
/// jump list's rows after it.
pub(super) fn well_rows(rows: &[FlyoutRow]) -> Option<(usize, usize)> {
    let first = rows.iter().position(|row| matches!(row, FlyoutRow::JumpHeader { .. }))?;
    let count = rows[first..].iter().take_while(|row| row.in_well()).count();
    Some((first, first + count - 1))
}

/// Each shown row's index and box, in panel DIPs, for a panel `width` wide
/// with rows scrolled by `scroll` as `look` has them, the row `confirming`
/// grown, and each row taller by the wrapped lines `extra` gives it.
pub(super) fn row_boxes(
    rows: &[FlyoutRow],
    (width, look): (f32, RowLook),
    scroll: usize,
    confirming: Option<usize>,
    extra: &dyn Fn(usize) -> f32,
) -> Vec<(usize, LogicalRect)> {
    let well = well_rows(rows);
    let in_well = |index: usize| well.is_some_and(|(first, last)| (first..=last).contains(&index));
    let mut boxes: Vec<(usize, LogicalRect)> = Vec::with_capacity(rows.len());
    let mut y = PADDING;
    let mut scrolled = 0;
    let mut shown_scrolling = 0;
    for (index, row) in rows.iter().enumerate() {
        if look.scrolls(row) {
            if scrolled < scroll {
                scrolled += 1;
                continue;
            }
            if shown_scrolling == look.most_shown {
                continue;
            }
            shown_scrolling += 1;
        }
        let (before, height) = row.heights(confirming == Some(index), boxes.is_empty(), look.row);
        let height = height + extra(index);
        // Into or out of the well: its inset inside, then the gap.
        y += match boxes.last() {
            Some((previous, _)) if in_well(*previous) != in_well(index) => WELL_INSET + BLOCK_GAP,
            _ => before,
        };
        boxes.push((
            index,
            LogicalRect {
                left: PADDING,
                top: y,
                right: width - PADDING,
                bottom: y + height,
            },
        ));
        y += height;
    }
    boxes
}

/// The panel's height for its shown rows.
pub(super) fn panel_height(boxes: &[(usize, LogicalRect)]) -> f32 {
    boxes
        .last()
        .map_or(PADDING * 2.0, |(_, last)| last.bottom + PADDING)
}

impl WindowFlyout {
    pub(super) fn panel_size(&self) -> LogicalSize {
        match self.cards {
            Some(layout) => cards_panel(&self.card_widths(), layout, self.grown, self.has_new_window()),
            None => LogicalSize {
                width: self.list_width(),
                height: panel_height(&self.panel_boxes()),
            },
        }
    }

    /// A list's width: a menu as wide as its words, within its bounds.
    fn list_width(&self) -> f32 {
        match self.kind {
            kind if kind.fits_words() && self.fitted.width > 0.0 => self.fitted.width,
            _ => self.panel_width(),
        }
    }

    /// Each shown row's index and box, in window DIPs.
    pub(super) fn boxes(&self) -> Vec<(usize, LogicalRect)> {
        match self.cards {
            Some(layout) => self.card_boxes(layout),
            None => self.list_boxes(),
        }
    }

    /// Each shown row's box in the panel, before the window's shadow margin.
    fn panel_boxes(&self) -> Vec<(usize, LogicalRect)> {
        let confirming = self.confirm.as_ref().map(|confirm| confirm.row);
        let extra = |index: usize| self.fitted.extra_height(index, confirming == Some(index));
        row_boxes(
            &self.rows,
            (self.list_width(), self.row_look()),
            self.scroll,
            confirming,
            &extra,
        )
    }

    fn list_boxes(&self) -> Vec<(usize, LogicalRect)> {
        self.panel_boxes()
            .into_iter()
            .map(|(index, rect)| {
                (
                    index,
                    LogicalRect {
                        left: rect.left + MARGIN,
                        top: rect.top + MARGIN,
                        right: rect.right + MARGIN,
                        bottom: rect.bottom + MARGIN,
                    },
                )
            })
            .collect()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::menu_action::MenuAction;
    use super::super::rows::{FlyoutRow, MOST_ROWS_SHOWN, ROW, RowLook};
    use super::{panel_height, row_boxes, well_rows};

    fn window(id: u64) -> FlyoutRow {
        FlyoutRow::Window {
            id,
            own_icon: None,
            icon: None,
            initial: 'A',
            title: format!("Window {id}"),
            active: false,
            hung: false,
            closable: true,
            badge: Default::default(),
            card: Default::default(),
        }
    }

    fn action(action: MenuAction) -> FlyoutRow {
        FlyoutRow::Action { action, label: "row".to_owned(), note: None, separated: false, confirm: None, access: None }
    }

    fn tops(rows: &[FlyoutRow]) -> Vec<f32> {
        let look = RowLook { row: 32.0, ..RowLook::LIST };
        row_boxes(rows, (240.0, look), 0, None, &|_| 0.0).iter().map(|(_, rect)| rect.top).collect()
    }

    #[test]
    fn rows_stack_and_the_new_window_row_closes_the_list() {
        let rows = vec![window(1), window(2), FlyoutRow::NewWindow { slot: 9 }];
        let boxes = row_boxes(&rows, (280.0, RowLook::LIST), 0, None, &|_| 0.0);
        assert_eq!(boxes.len(), 3);
        assert_eq!(boxes[0].1.top, 8.0);
        assert_eq!(boxes[1].1.top, 8.0 + ROW);
        assert_eq!(boxes[2].1.top, 8.0 + 2.0 * ROW + 8.0);
        assert_eq!(panel_height(&boxes), 16.0 + 2.0 * 36.0 + 40.0);
    }

    #[test]
    fn past_twelve_windows_the_list_scrolls_by_whole_rows_and_keeps_new_window() {
        let mut rows: Vec<FlyoutRow> = (0..30).map(window).collect();
        rows.push(FlyoutRow::NewWindow { slot: 9 });
        let boxes = row_boxes(&rows, (280.0, RowLook::LIST), 5, None, &|_| 0.0);
        assert_eq!(boxes.len(), MOST_ROWS_SHOWN + 1);
        assert_eq!(boxes[0].0, 5);
        assert_eq!(boxes.last().map(|(index, _)| *index), Some(30));
    }

    #[test]
    fn the_well_holds_the_header_and_its_rows_with_its_inset_and_the_gap_at_the_boundary_only() {
        let header = FlyoutRow::JumpHeader { name: "App".to_owned(), icon: None };
        let well = vec![header, FlyoutRow::Category { text: "Tasks".to_owned() }, action(MenuAction::JumpItem(0))];
        let mut below = well.clone();
        below.extend([action(MenuAction::PinToBar), action(MenuAction::CloseWindow)]);
        assert_eq!(well_rows(&below), Some((0, 2)));
        assert_eq!(tops(&below), [8.0, 40.0, 68.0, 112.0, 144.0], "the header, a heading 28, then 4 and 8 out");
        let mut above = vec![action(MenuAction::PinToBar)];
        above.extend(well);
        assert_eq!(well_rows(&above), Some((1, 3)));
        assert_eq!(tops(&above), [8.0, 52.0, 84.0, 112.0], "8 and 4 into the well, its order kept");
        assert_eq!(well_rows(&[action(MenuAction::JumpItem(0))]), None, "no header, no well round the rows");
    }
}
