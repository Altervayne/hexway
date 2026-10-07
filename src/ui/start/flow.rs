//! Start's ordered flow in DIPs: the model's cell flow, each placement mapped
//! onto the grid of 40 DIP cells, 8 apart. The flow itself, and the parity it
//! keeps with a grid twice as coarse, live with the model.

// -- Crate Imports --
use crate::config::{CellPlacement, TileSize, flow_cells};
use crate::render::LogicalRect;

/// Grid cells: 40 square, 8 apart.
pub(super) const CELL: f32 = 40.0;
pub(super) const PITCH: f32 = 48.0;
/// The compact grid is 12 columns wide.
pub(super) const COLUMNS: u32 = crate::config::GRID_COLUMNS;

/// Where one tile lands, in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Placed {
    pub(super) column: u32,
    pub(super) row: u32,
    pub(super) columns: u32,
    pub(super) rows: u32,
}

impl Placed {
    /// The tile's box in DIPs, with the grid's top-left at `origin`.
    pub(super) fn bounds(self, origin_left: f32, origin_top: f32) -> LogicalRect {
        let left = origin_left + self.column as f32 * PITCH;
        let top = origin_top + self.row as f32 * PITCH;
        LogicalRect {
            left,
            top,
            right: left + self.columns as f32 * PITCH - (PITCH - CELL),
            bottom: top + self.rows as f32 * PITCH - (PITCH - CELL),
        }
    }
}

impl From<CellPlacement> for Placed {
    fn from(placement: CellPlacement) -> Placed {
        Placed {
            column: placement.column,
            row: placement.row,
            columns: placement.columns,
            rows: placement.rows,
        }
    }
}

/// Place footprints of `(columns, rows)` cells on a grid `columns` wide.
pub(super) fn flow(footprints: &[(u32, u32)], columns: u32) -> Vec<Placed> {
    flow_cells(footprints, columns)
        .into_iter()
        .map(Placed::from)
        .collect()
}

/// The footprints of a page's sizes.
pub(super) fn footprints(sizes: impl Iterator<Item = TileSize>) -> Vec<(u32, u32)> {
    sizes.map(TileSize::cells).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Placed;

    #[test]
    fn a_placement_maps_onto_the_forty_dip_cells() {
        let boxes = Placed {
            column: 1,
            row: 2,
            columns: 4,
            rows: 2,
        }
        .bounds(16.0, 144.0);
        assert_eq!(
            (boxes.left, boxes.top, boxes.width(), boxes.height()),
            (64.0, 240.0, 184.0, 88.0)
        );
    }
}
