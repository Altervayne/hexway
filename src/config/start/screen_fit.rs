//! A layout stored on its 12 rows, placed for a screen that shows fewer. An
//! item whose cells lie within the shown rows shows exactly at home; one in
//! a row the screen lacks visits the first page after its own with room, a
//! page added past the last when none has any, and keeps its home. An item
//! taller than the shown rows that starts on the first row stays home, cut
//! at the grid's foot. Nothing here is written: the layout Start shows and
//! the tree the edits run on both pass through it, so they agree, and an
//! edit writes a visiting item only when it moves it.

// -- Crate Imports --
use super::flow::{CellPlacement, GRID_COLUMNS, flow_cells};
use super::grid::{Occupancy, at};
use super::grid_pages::{LayoutCells, distribute};
use super::layout::{StartItem, StartLayout, StartPage};
use super::occupancy::shown_grid;

/// Where an item shown away from home lives: its page, its rows there and
/// its columns, from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisitHome {
    pub page: usize,
    pub row: u32,
    pub rows: u32,
    pub column: u32,
    pub columns: u32,
}

/// A layout as a screen of fewer rows shows it, with the home of each item
/// shown away from it, page by page in the items' order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FittedLayout {
    pub layout: StartLayout,
    pub homes: Vec<Vec<Option<VisitHome>>>,
}

/// `layout` as a screen of `rows` rows shows it: on each page, its own
/// items that stay home, in order, then the items visiting it, in the order
/// they arrive. Its notice counts the visitors.
pub fn fit_layout(layout: StartLayout, rows: u32) -> FittedLayout {
    let cells: Vec<Vec<CellPlacement>> = layout.pages.iter().map(page_cells).collect();
    let fit = fit_to_rows(&cells, rows);
    let StartLayout {
        pages,
        mut notice,
        app_icons,
    } = layout;
    let mut named: Vec<(Option<String>, Option<String>)> = Vec::with_capacity(fit.cells.pages);
    let mut items: Vec<Vec<(StartItem, Option<VisitHome>)>> = Vec::with_capacity(pages.len());
    for (page, shown) in pages.into_iter().enumerate() {
        named.push((shown.name, shown.record));
        let homes = shown.items.into_iter().enumerate().map(|(index, item)| {
            let cell = cells[page][index];
            let home = fit.visiting[page][index].then_some(VisitHome {
                page,
                row: cell.row,
                rows: cell.rows,
                column: cell.column,
                columns: cell.columns,
            });
            (item, home)
        });
        items.push(homes.collect());
    }
    named.resize(fit.cells.pages, (None, None));
    let mut homes = Vec::with_capacity(fit.cells.pages);
    let pages = distribute(items, &fit.cells)
        .into_iter()
        .zip(named)
        .map(|(placed, (name, record))| {
            let mut page = StartPage {
                name,
                items: Vec::with_capacity(placed.len()),
                record,
                cells: Vec::with_capacity(placed.len()),
            };
            let mut page_homes = Vec::with_capacity(placed.len());
            for ((item, home), cell) in placed {
                page.items.push(item);
                page.cells.push(cell);
                page_homes.push(home);
            }
            homes.push(page_homes);
            page
        })
        .collect();
    notice.fitted = fit.visiting_count();
    notice.fitted_on = fit.first_visited();
    FittedLayout {
        layout: StartLayout {
            pages,
            notice,
            app_icons,
        },
        homes,
    }
}

/// A page's cells: those the layout gives, or the ordered flow for a page
/// made without them.
fn page_cells(page: &StartPage) -> Vec<CellPlacement> {
    if page.cells.len() == page.items.len() {
        return page.cells.clone();
    }
    let footprints: Vec<(u32, u32)> = page.items.iter().map(|item| item.footprint().cells()).collect();
    flow_cells(&footprints, GRID_COLUMNS)
}

/// Where every item of a layout shows on a screen of fewer rows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScreenFit {
    /// For each page's items, in order: the page it shows on and its cell,
    /// as tall as its footprint.
    pub cells: LayoutCells,
    /// For each page's items, in order: whether it shows away from home.
    pub visiting: Vec<Vec<bool>>,
}

impl ScreenFit {
    /// How many items show away from home.
    pub fn visiting_count(&self) -> usize {
        self.visiting.iter().flatten().filter(|visiting| **visiting).count()
    }

    /// The first page an item away from home shows on.
    pub fn first_visited(&self) -> Option<usize> {
        self.cells
            .placed
            .iter()
            .flatten()
            .zip(self.visiting.iter().flatten())
            .filter(|(_, visiting)| **visiting)
            .map(|((page, _), _)| *page)
            .min()
    }
}

/// `cell` cut to a grid of `rows` rows: the part of it such a grid holds.
pub fn cut_to_rows(cell: CellPlacement, rows: u32) -> CellPlacement {
    let room = rows.saturating_sub(cell.row).max(1);
    CellPlacement {
        rows: cell.rows.min(room),
        ..cell
    }
}

/// Where each item of `pages`, at the cells the stored grid gives them,
/// shows on a screen of `rows` rows.
pub fn fit_to_rows(pages: &[Vec<CellPlacement>], rows: u32) -> ScreenFit {
    let bounds = shown_grid(rows);
    let rows = bounds.rows;
    let mut occupancy: Vec<Occupancy> = pages.iter().map(|_| Occupancy::new(bounds)).collect();
    let mut placed: Vec<Vec<Option<(usize, CellPlacement)>>> =
        pages.iter().map(|cells| vec![None; cells.len()]).collect();
    let mut visiting: Vec<Vec<bool>> = pages.iter().map(|cells| vec![false; cells.len()]).collect();
    for (page, cells) in pages.iter().enumerate() {
        for (index, cell) in cells.iter().enumerate() {
            let folds = cell.row == 0 && cell.rows > rows;
            if cell.row.saturating_add(cell.rows) <= rows || folds {
                occupancy[page].take(cut_to_rows(*cell, rows));
                placed[page][index] = Some((page, *cell));
            }
        }
    }
    for page in 0..pages.len() {
        for index in 0..pages[page].len() {
            if placed[page][index].is_some() {
                continue;
            }
            let cell = pages[page][index];
            let footprint = (cell.columns.clamp(1, bounds.columns), cell.rows.clamp(1, rows));
            let mut target = page + 1;
            let shown = loop {
                let added = target >= occupancy.len();
                if added {
                    occupancy.push(Occupancy::new(bounds));
                }
                match occupancy[target].first(footprint) {
                    Some(free) => {
                        occupancy[target].take(free);
                        break free;
                    }
                    // A page just added holds any footprint cut to the grid.
                    None if added => break at((0, 0), footprint),
                    None => target += 1,
                }
            };
            placed[page][index] = Some((target, CellPlacement { rows: cell.rows, ..shown }));
            visiting[page][index] = true;
        }
    }
    ScreenFit {
        cells: LayoutCells {
            placed: placed
                .into_iter()
                .map(|cells| cells.into_iter().flatten().collect())
                .collect(),
            pages: occupancy.len(),
            moved: Vec::new(),
            spilled: Vec::new(),
        },
        visiting,
    }
}
