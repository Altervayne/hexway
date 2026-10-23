//! A grid's size and which of its cells are taken. A page stores 12 x 12
//! cells and shows as many rows as its screen has room for (`shown_grid`);
//! a tab of a tab panel is as wide as its panel and a row shorter, so a grid
//! carries its own size and every placement rule (`grid`) reads it from
//! there. Arithmetic on cells saturates, so a hand-edited cell far off any
//! grid never overflows.

// -- Crate Imports --
use super::flow::{CellPlacement, GRID_COLUMNS, GRID_ROWS};
use super::grid::{Anchor, at};

/// A grid's size in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridBounds {
    pub columns: u32,
    pub rows: u32,
}

/// A page's grid, as it is stored.
pub const PAGE_GRID: GridBounds = GridBounds {
    columns: GRID_COLUMNS,
    rows: GRID_ROWS,
};

/// A page's grid as a screen showing `rows` rows shows it: from one row to
/// the stored grid.
pub fn shown_grid(rows: u32) -> GridBounds {
    GridBounds {
        columns: GRID_COLUMNS,
        rows: rows.clamp(1, GRID_ROWS),
    }
}

impl GridBounds {
    /// Whether every cell of `placed` is on the grid.
    pub fn holds(self, placed: CellPlacement) -> bool {
        placed.column.saturating_add(placed.columns) <= self.columns
            && placed.row.saturating_add(placed.rows) <= self.rows
    }

    /// `wanted` moved inward just enough for a footprint to fit on the grid.
    pub fn kept_inside(self, wanted: Anchor, (columns, rows): (u32, u32)) -> Anchor {
        (
            wanted.0.min(self.columns.saturating_sub(columns)),
            wanted.1.min(self.rows.saturating_sub(rows)),
        )
    }

    /// A footprint cut to the grid: one wider or taller is read as the whole
    /// width or height.
    pub fn held(self, (columns, rows): (u32, u32)) -> (u32, u32) {
        (columns.clamp(1, self.columns.max(1)), rows.clamp(1, self.rows.max(1)))
    }
}

/// Which cells of a grid are taken.
#[derive(Clone)]
pub(in crate::config::start) struct Occupancy {
    bounds: GridBounds,
    taken: Vec<bool>,
}

impl Occupancy {
    pub(in crate::config::start) fn new(bounds: GridBounds) -> Occupancy {
        Occupancy {
            bounds,
            taken: vec![false; bounds.columns as usize * bounds.rows as usize],
        }
    }

    fn is_taken(&self, column: u32, row: u32) -> bool {
        self.taken[row as usize * self.bounds.columns as usize + column as usize]
    }

    /// Whether `placed` lies inside the grid on free cells.
    pub(in crate::config::start) fn fits(&self, placed: CellPlacement) -> bool {
        self.bounds.holds(placed)
            && (placed.row..placed.row + placed.rows).all(|row| {
                (placed.column..placed.column + placed.columns).all(|column| !self.is_taken(column, row))
            })
    }

    pub(in crate::config::start) fn take(&mut self, placed: CellPlacement) {
        if !self.bounds.holds(placed) {
            return;
        }
        let width = self.bounds.columns as usize;
        for row in placed.row..placed.row + placed.rows {
            for column in placed.column..placed.column + placed.columns {
                self.taken[row as usize * width + column as usize] = true;
            }
        }
    }

    /// The free anchor for a `columns` x `rows` footprint nearest `wanted`,
    /// ties to the upper, then the left one.
    pub(in crate::config::start) fn nearest(&self, (columns, rows): (u32, u32), wanted: Anchor) -> Option<CellPlacement> {
        let mut best: Option<(u64, CellPlacement)> = None;
        for row in 0..=self.bounds.rows.saturating_sub(rows) {
            for column in 0..=self.bounds.columns.saturating_sub(columns) {
                let placed = at((column, row), (columns, rows));
                if !self.fits(placed) {
                    continue;
                }
                let across = u64::from(column.abs_diff(wanted.0));
                let down = u64::from(row.abs_diff(wanted.1));
                let distance = across * across + down * down;
                if best.is_none_or(|(held, _)| distance < held) {
                    best = Some((distance, placed));
                }
            }
        }
        best.map(|(_, placed)| placed)
    }

    /// The first free anchor for a footprint, row by row.
    pub(in crate::config::start) fn first(&self, footprint: (u32, u32)) -> Option<CellPlacement> {
        let bounds = self.bounds;
        (0..=bounds.rows.saturating_sub(footprint.1))
            .flat_map(|row| {
                (0..=bounds.columns.saturating_sub(footprint.0)).map(move |column| (column, row))
            })
            .map(|anchor| at(anchor, footprint))
            .find(|placed| self.fits(*placed))
    }
}
