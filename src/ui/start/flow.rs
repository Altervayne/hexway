//! Start's ordered flow: each tile goes at the first place, scanning forward
//! from the previous tile, where its cells are free; a tile two cells tall
//! wraps to the next even row. The cursor only moves
//! forward, so a hole a large tile leaves stays a hole, and reading order is
//! keyboard order is saved order. With only even footprints on a page this is,
//! cell for cell, the same flow on a grid twice as coarse, six units across,
//! which the parity test holds.

// -- Crate Imports --
use crate::config::TileSize;
use crate::render::LogicalRect;

/// Grid cells: 40 square, 8 apart.
pub(super) const CELL: f32 = 40.0;
pub(super) const PITCH: f32 = 48.0;
/// The compact grid is 12 columns wide.
pub(super) const COLUMNS: u32 = 12;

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

/// Place footprints of `(columns, rows)` cells on a grid `columns` wide, in
/// order. Rows grow as needed; a tile past the last row overflows.
pub(super) fn flow(footprints: &[(u32, u32)], columns: u32) -> Vec<Placed> {
    let mut occupied: Vec<Vec<bool>> = Vec::new();
    let free = |occupied: &Vec<Vec<bool>>, row: u32, column: u32, width: u32, height: u32| {
        (row..row + height).all(|r| {
            (column..column + width).all(|c| {
                !occupied
                    .get(r as usize)
                    .and_then(|cells| cells.get(c as usize))
                    .copied()
                    .unwrap_or(false)
            })
        })
    };
    let (mut cursor_row, mut cursor_column) = (0, 0);
    footprints
        .iter()
        .map(|&(width, height)| {
            let width = width.min(columns).max(1);
            let (mut row, mut column) = (cursor_row, cursor_column);
            loop {
                if column + width > columns {
                    // An even-height tile wraps to the next even row, keeping
                    // to the rows of the grid twice as coarse; a small tile
                    // wraps to the next row.
                    row += if height % 2 == 0 { 2 - row % 2 } else { 1 };
                    column = 0;
                } else if free(&occupied, row, column, width, height) {
                    break;
                } else {
                    column += 1;
                }
            }
            for r in row..row + height {
                if occupied.len() <= r as usize {
                    occupied.resize(r as usize + 1, vec![false; columns as usize]);
                }
                for c in column..column + width {
                    occupied[r as usize][c as usize] = true;
                }
            }
            cursor_row = row;
            cursor_column = column + width;
            Placed {
                column,
                row,
                columns: width,
                rows: height,
            }
        })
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
    use super::{Placed, flow};

    /// The flow on a grid twice as coarse, written as directly as it reads: a
    /// tile goes at the first free place from the cursor on, and a tile that
    /// does not fit across wraps one unit row down.
    fn unit_flow(footprints: &[(u32, u32)], columns: u32) -> Vec<(u32, u32)> {
        let mut occupied: Vec<(u32, u32)> = Vec::new();
        let (mut cursor_row, mut cursor_column) = (0, 0);
        footprints
            .iter()
            .map(|&(width, height)| {
                let (mut row, mut column) = (cursor_row, cursor_column);
                loop {
                    let free = (row..row + height)
                        .all(|r| (column..column + width).all(|c| !occupied.contains(&(r, c))));
                    if column + width > columns {
                        row += 1;
                        column = 0;
                    } else if free {
                        break;
                    } else {
                        column += 1;
                    }
                }
                for r in row..row + height {
                    for c in column..column + width {
                        occupied.push((r, c));
                    }
                }
                cursor_row = row;
                cursor_column = column + width;
                (column, row)
            })
            .collect()
    }

    /// A full first page in unit sizes: a wide tile, four small ones, a large
    /// one, then small tiles to the end (small 1 x 1, wide 2 x 1, large 2 x 2).
    const SEED_PAGE: [(u32, u32); 16] = [
        (2, 1),
        (1, 1),
        (1, 1),
        (1, 1),
        (1, 1),
        (2, 2),
        (1, 1),
        (1, 1),
        (1, 1),
        (1, 1),
        (1, 1),
        (1, 1),
        (1, 1),
        (1, 1),
        (1, 1),
        (1, 1),
    ];

    /// The cell placements of `units` doubled must be the unit placements
    /// doubled.
    fn assert_parity(units: &[(u32, u32)]) {
        let doubled: Vec<(u32, u32)> = units.iter().map(|&(w, h)| (w * 2, h * 2)).collect();
        let cells = flow(&doubled, 12);
        for (unit, cell) in unit_flow(units, 6).iter().zip(&cells) {
            assert_eq!(
                (cell.column, cell.row),
                (unit.0 * 2, unit.1 * 2),
                "{units:?}: {cell:?}"
            );
        }
    }

    #[test]
    fn the_cell_flow_matches_the_unit_flow_cell_for_cell() {
        assert_parity(&SEED_PAGE);
        // The wide tile sits at the top-left and the large one right under it.
        let units = unit_flow(&SEED_PAGE, 6);
        assert_eq!(units[0], (0, 0));
        assert_eq!(units[5], (0, 1));
        assert_eq!(units[6], (2, 1));
    }

    #[test]
    fn any_page_of_even_footprints_flows_as_the_unit_flow() {
        let mut seed = 0x2545_F491_u32;
        for _ in 0..500 {
            let units: Vec<(u32, u32)> = (0..14)
                .map(|_| {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    [(1, 1), (2, 1), (2, 2)][(seed % 3) as usize]
                })
                .collect();
            assert_parity(&units);
        }
    }

    #[test]
    fn small_tiles_fill_the_holes_and_the_cursor_never_goes_back() {
        let placed = flow(&[(4, 4), (2, 2), (1, 1), (1, 1)], 12);
        assert_eq!((placed[1].column, placed[1].row), (4, 0));
        assert_eq!((placed[2].column, placed[2].row), (6, 0));
        assert_eq!((placed[3].column, placed[3].row), (7, 0));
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
