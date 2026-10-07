//! Start's ordered flow, in cells: each tile goes at the first place, scanning
//! forward from the previous tile, where its cells are free; a tile two cells
//! tall wraps to the next even row. The cursor only moves forward, so a hole a
//! large tile leaves stays a hole, and reading order is keyboard order is saved
//! order. With only even footprints on a page this is, cell for cell, the same
//! flow on a grid twice as coarse, six units across, which the parity test
//! holds. Drawing maps the cells to DIPs; the edits use the same function to
//! tell whether a page overflows.

// -- Crate Imports --
use super::size::TileSize;

/// The compact grid: 12 columns of cells by 8 rows.
pub const GRID_COLUMNS: u32 = 12;
pub const GRID_ROWS: u32 = 8;

/// Where one tile lands, in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellPlacement {
    pub column: u32,
    pub row: u32,
    pub columns: u32,
    pub rows: u32,
}

impl CellPlacement {
    /// Whether any of the tile's cells fall below the grid's last row.
    pub fn overflows(self, rows: u32) -> bool {
        self.row + self.rows > rows
    }
}

/// Place footprints of `(columns, rows)` cells on a grid `columns` wide, in
/// order. Rows grow as needed; a tile past the last row overflows.
pub fn flow_cells(footprints: &[(u32, u32)], columns: u32) -> Vec<CellPlacement> {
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
            CellPlacement {
                column,
                row,
                columns: width,
                rows: height,
            }
        })
        .collect()
}

/// Whether tiles of `sizes`, in order, all fit on the compact grid.
pub fn page_fits(sizes: impl Iterator<Item = TileSize>) -> bool {
    let footprints: Vec<(u32, u32)> = sizes.map(TileSize::cells).collect();
    flow_cells(&footprints, GRID_COLUMNS)
        .iter()
        .all(|placed| !placed.overflows(GRID_ROWS))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{flow_cells, page_fits};
    use crate::config::start::size::TileSize;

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
        let cells = flow_cells(&doubled, 12);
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
        let placed = flow_cells(&[(4, 4), (2, 2), (1, 1), (1, 1)], 12);
        assert_eq!((placed[1].column, placed[1].row), (4, 0));
        assert_eq!((placed[2].column, placed[2].row), (6, 0));
        assert_eq!((placed[3].column, placed[3].row), (7, 0));
    }

    #[test]
    fn a_page_fits_until_a_tile_falls_below_the_last_row() {
        let mediums = |count| std::iter::repeat_n(TileSize::Medium, count);
        // Six mediums across, four rows of them: twenty-four fill the grid.
        assert!(page_fits(mediums(24)));
        assert!(!page_fits(mediums(25)));
        assert!(page_fits(std::iter::repeat_n(TileSize::Large, 6)));
        assert!(!page_fits(std::iter::repeat_n(TileSize::Large, 7)));
    }
}
