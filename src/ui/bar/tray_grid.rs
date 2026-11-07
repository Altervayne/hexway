//! The Wide bar's tray grid: every End group of cells (the chevron, the tray
//! icons, Hexway's indicators), and the recording dot as a one-cell grid of
//! its own, lays out in rows of seven 28 x 28 plates on a
//! 32 DIP pitch, rows abutting, left to right on both edges, the last row
//! left-aligned. Placement is in axis terms; the hit spans across the band
//! are computed in bar-local terms, where a right bar's column order is the
//! same as a left bar's, then mapped back onto the cross axis.

// -- Crate Imports --
use super::axis_rect::AxisRect;
use super::end_groups::is_square_kind;
use super::hit_areas::Span;
use super::layout::WidgetPath;
use super::plan::Item;
use super::spec::BarSpec;
use crate::config::DockEdge;

/// Cells per row, a slot's pitch along a row, and a plate's side.
pub(super) const COLUMNS: usize = 7;
pub(super) const PITCH: f32 = 32.0;
pub(super) const CELL: f32 = 28.0;
/// How far a cell's hit reaches into the slot beside it.
const SLOT_REACH: f32 = 2.0;

/// Each grid cell's hit span across the band, in cross terms.
pub(super) type GridHits = Vec<(WidgetPath, Span)>;

/// Whether the End groups of cells on this bar lay out as grids.
pub(super) fn is_grid(spec: &BarSpec) -> bool {
    spec.has_tray_grid()
}

/// Whether `group` is a grid on this bar: the tray's cells, or the
/// recording dot alone.
pub(super) fn is_grid_group(spec: &BarSpec, group: &[Item]) -> bool {
    is_grid(spec) && group.first().is_some_and(|item| is_square_kind(item.module.kind))
}

/// A grid of `cells` cells' extent along the bar.
pub(super) fn grid_main(cells: usize) -> f32 {
    cells.div_ceil(COLUMNS) as f32 * CELL
}

/// Place a grid group from `start_main`. `column` is the element column's
/// cross start and length from the screen edge, `band` the bar's width.
/// Returns each cell's plate in model order and its hit span across the band
/// (cross terms): column 0 reaches the band's start, a full row's last cell
/// its end, and a part-filled row's last cell only its slot's end, so the
/// remainder of that row is a miss.
pub(super) fn place_grid(
    start_main: f32,
    column: (f32, f32),
    edge: DockEdge,
    band: f32,
    group: &[Item],
) -> (Vec<(Item, AxisRect)>, GridHits) {
    let (cross, width) = column;
    let right = edge == DockEdge::Right;
    let column_left = if right { band - cross - width } else { cross };
    let mut placed = Vec::with_capacity(group.len());
    let mut hits = Vec::with_capacity(group.len());
    for (index, item) in group.iter().enumerate() {
        let (row, column_index) = (index / COLUMNS, index % COLUMNS);
        let in_row = (group.len() - row * COLUMNS).min(COLUMNS);
        let slot = PITCH * column_index as f32;
        let plate_cross = if right { cross + width - CELL - slot } else { cross + slot };
        placed.push((
            *item,
            AxisRect {
                main: start_main + CELL * row as f32,
                main_length: CELL,
                cross: plate_cross,
                cross_length: CELL,
            },
        ));
        let left = column_left + slot;
        let near = if column_index == 0 { 0.0 } else { left - SLOT_REACH };
        let far = if column_index + 1 < in_row {
            left + PITCH - SLOT_REACH
        } else if in_row == COLUMNS {
            band
        } else {
            left + PITCH
        };
        let span = if right { Span { start: band - far, end: band - near } } else { Span { start: near, end: far } };
        hits.push((item.path, span));
    }
    (placed, hits)
}
