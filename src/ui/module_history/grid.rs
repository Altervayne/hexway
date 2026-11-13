//! The history window's grid: the cells Screenshots and Recordings can be
//! shown as (168 by 118, a well of 168 by 96 over a caption of 22, 8 apart
//! and 8 in from the list's sides), how many columns a width holds, the view
//! the person chose, where the cursor goes on an arrow, and how far the cells
//! slide to come out from under the detail sheet.

// -- Crate Imports --
use super::layout::{Line, Placed, TRACK_WIDTH};
use super::model::{HistoryFilter, Section};
use super::sheet::{PREVIEW_HEIGHT, PREVIEW_WIDTH};
use crate::render::DpiScale;
use crate::ui::status::HistoryPanel;

pub(super) const CELL_WIDTH: f32 = 168.0;
pub(super) const CELL_HEIGHT: f32 = 118.0;
/// The well's height; the caption takes what is left of the cell.
pub(super) const CELL_WELL: f32 = 96.0;
pub(super) const CELL_GAP: f32 = 8.0;
/// How far in from the list's sides the first column sits.
pub(super) const GRID_SIDE: f32 = 8.0;
/// A cell's offset inside its line, which keeps the gap between lines to 8.
pub(super) const CELL_INSET: f32 = 4.0;
/// A line of cells, and the last one of a section, which keeps 8 under it.
pub(super) const LINE: f32 = CELL_HEIGHT + 2.0 * CELL_INSET;
pub(super) const LAST_LINE: f32 = LINE + CELL_INSET;

/// How the entries of a picture filter are laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HistoryView {
    #[default]
    Grid,
    List,
}

impl HistoryView {
    /// Both views, in the order the strip's toggle shows them.
    pub const BOTH: [HistoryView; 2] = [HistoryView::Grid, HistoryView::List];
}

/// The boxes the window draws pictures in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThumbBox {
    /// A row's well.
    Row,
    /// A grid cell's well.
    Cell,
    /// The detail sheet's preview.
    Preview,
}

/// The device pixels a picture is decoded for in `which` at `scale`: the
/// well inside its one pixel frame, so it is drawn one pixel to one pixel.
pub fn thumb_pixels(which: ThumbBox, scale: DpiScale) -> (u32, u32) {
    let side = |dips: f32| scale.logical_to_physical(dips).max(3) as u32 - 2;
    match which {
        ThumbBox::Row => HistoryPanel::picture_pixels(scale),
        ThumbBox::Cell => (side(CELL_WIDTH), side(CELL_WELL)),
        ThumbBox::Preview => (side(PREVIEW_WIDTH), side(PREVIEW_HEIGHT)),
    }
}

/// Whether `filter` lists pictures, so a grid and its toggle exist for it.
pub fn has_grid(filter: HistoryFilter) -> bool {
    matches!(filter, HistoryFilter::Screenshots | HistoryFilter::Recordings)
}

/// How many columns of cells a list `width` wide holds, at least one, the
/// scroll track's width at its right kept clear of them.
pub(super) fn columns(width: f32) -> usize {
    let room = width - TRACK_WIDTH - GRID_SIDE + CELL_GAP;
    ((room / (CELL_WIDTH + CELL_GAP)).floor().max(1.0)) as usize
}

/// The left edge of column `column` in a list whose left edge is `origin`.
pub(super) fn cell_left(origin: f32, column: usize) -> f32 {
    origin + GRID_SIDE + column as f32 * (CELL_WIDTH + CELL_GAP)
}

/// How far the cells slide left so the one spanning `cell` (its left and its
/// right, from the list's left edge) clears a sheet whose left edge is at
/// `sheet_left`: none when it already does, and never so far that the cell
/// leaves the list.
pub(super) fn clear_pan(cell: (f32, f32), sheet_left: f32) -> f32 {
    let over = cell.1 + CELL_GAP - sheet_left;
    if over <= 0.0 { 0.0 } else { over.ceil().min(cell.0.max(0.0)) }
}

/// The cells each line of `placed` holds, as places in the model.
fn cell_lines<'a>(sections: &'a [Section], placed: &[Placed]) -> Vec<&'a [usize]> {
    placed
        .iter()
        .filter_map(|line| match line.line {
            Line::Cells { section, first, count } => sections.get(section)?.items.get(first..first + count),
            _ => None,
        })
        .collect()
}

/// The place the cursor goes to from the cell at place `from`: one cell
/// along in reading order for `across`, or one line up or down in the same
/// column (the last of a short line) for `down`. `None` where there is no
/// such cell.
pub(super) fn neighbour(sections: &[Section], placed: &[Placed], from: usize, (across, down): (isize, isize)) -> Option<usize> {
    let lines = cell_lines(sections, placed);
    let (row, column) = lines.iter().enumerate().find_map(|(row, cells)| Some((row, cells.iter().position(|place| *place == from)?)))?;
    if across != 0 {
        let before: usize = lines[..row].iter().map(|cells| cells.len()).sum();
        return lines.concat().get(before.checked_add(column)?.checked_add_signed(across)?).copied();
    }
    let cells = lines.get(row.checked_add_signed(down)?)?;
    cells.get(column.min(cells.len().checked_sub(1)?)).copied()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CELL_WIDTH, LAST_LINE, LINE, TRACK_WIDTH, cell_left, clear_pan, columns, has_grid, neighbour};
    use crate::ui::module_history::layout::place_lines;
    use crate::ui::module_history::model::{DayGroup, HistoryFilter, Section};

    fn section(group: DayGroup, items: &[usize]) -> Section {
        Section { group: Some(group), date: None, items: items.to_vec() }
    }

    #[test]
    fn the_columns_follow_the_width_three_at_880_two_at_640_and_never_none() {
        assert_eq!(columns(880.0 - 193.0), 3);
        assert_eq!(columns(640.0 - 193.0), 2);
        assert_eq!(columns(1400.0 - 193.0), 6);
        assert_eq!(columns(100.0), 1);
        assert_eq!(columns(0.0), 1);
        // Three cells end at 8 + 504 + 16 = 528; the 12 DIP track lies right of them.
        assert_eq!(columns(528.0 + 12.0), 3, "exactly three cells, their gaps and the track");
        assert_eq!(columns(528.0 + 12.0 - 1.0), 2, "a pixel short: the third column would reach into the track");
        for width in 300..1400 {
            let width = width as f32;
            let last = cell_left(0.0, columns(width) - 1) + CELL_WIDTH;
            assert!(columns(width) == 1 || last <= width - TRACK_WIDTH, "{width}: the last cell ends at {last}");
        }
    }

    #[test]
    fn a_grid_exists_only_for_the_picture_filters() {
        let with: Vec<HistoryFilter> = HistoryFilter::RAIL.into_iter().filter(|filter| has_grid(*filter)).collect();
        assert_eq!(with, [HistoryFilter::Screenshots, HistoryFilter::Recordings]);
    }

    #[test]
    fn a_cell_under_the_sheet_slides_clear_of_it_and_one_already_clear_stays() {
        // Three columns in a list 687 wide: the sheet's edge is at 407.
        assert_eq!(clear_pan((8.0, 176.0), 407.0), 0.0, "the first column is clear");
        assert_eq!(clear_pan((184.0, 352.0), 407.0), 0.0, "the second column ends 55 short of the sheet");
        assert_eq!(clear_pan((360.0, 528.0), 407.0), 129.0, "the third slides until its edge and the gap meet the sheet");
        assert_eq!(clear_pan((8.0, 176.0), 167.0), 8.0, "at 640 the first column slides to the list's edge and no further");
    }

    #[test]
    fn the_arrows_walk_the_cells_in_two_dimensions_across_day_groups() {
        let sections = [section(DayGroup::Today, &[0, 1, 2, 3]), section(DayGroup::Yesterday, &[4, 5])];
        let (placed, height) = place_lines(&sections, Some(3));
        assert_eq!(height, 2.0 * 24.0 + LINE + LAST_LINE + LAST_LINE, "two headers, a full line, its short last and the next section's one");
        let go = |from, step| neighbour(&sections, &placed, from, step);
        assert_eq!(go(0, (1, 0)), Some(1));
        assert_eq!(go(2, (1, 0)), Some(3), "Right at the end of a line goes to the next line's first cell");
        assert_eq!(go(3, (-1, 0)), Some(2));
        assert_eq!(go(5, (1, 0)), None, "the last cell has nothing after it");
        assert_eq!(go(0, (-1, 0)), None);
        assert_eq!(go(1, (0, 1)), Some(3), "down from the second column lands on the short line's only cell");
        assert_eq!(go(2, (0, 1)), Some(3), "the third column clamps to the last cell of a short line");
        assert_eq!(go(3, (0, 1)), Some(4), "down from the short line goes into the next group's first line");
        assert_eq!(go(5, (0, -1)), Some(3), "up from the second of the last group's line");
        assert_eq!(go(1, (0, -1)), None, "nothing above the first line");
        assert_eq!(go(5, (0, 1)), None);
        assert_eq!(go(99, (1, 0)), None, "a place the grid does not hold");
    }
}
