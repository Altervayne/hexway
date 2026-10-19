//! A layout's pages resolved together, so no tile is ever left unseen: each
//! page first places its own items (`grid`), then every item its page had no
//! room for goes, in order, to the first free cell of the pages after it,
//! and when none has room, to a page past the last that shows only until
//! the next edit writes it. Nothing here writes; the layout and the tree the
//! edits run on both distribute their items through it, so they agree.

// -- Crate Imports --
use super::flow::{CellPlacement, GRID_COLUMNS, GRID_ROWS};
use super::grid::{Occupancy, Wanted, at, resolve_page};

/// Where every item of every page shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayoutCells {
    /// For each page's items, in order: the page it shows on and its cell.
    pub placed: Vec<Vec<(usize, CellPlacement)>>,
    /// How many pages show, those past the last included.
    pub pages: usize,
    /// Items that moved off a cell they named, on their own page, by page
    /// and place.
    pub moved: Vec<(usize, usize)>,
    /// Items that had no room on their page and show on a later one.
    pub spilled: Vec<(usize, usize)>,
}

impl LayoutCells {
    /// The first page an item with no room went to.
    pub fn first_landing(&self) -> Option<usize> {
        self.spilled
            .iter()
            .map(|(page, index)| self.placed[*page][*index].0)
            .min()
    }
}

/// Resolve every page's items together.
pub fn resolve_pages(pages: &[Vec<Wanted>]) -> LayoutCells {
    let mut occupancy: Vec<Occupancy> = Vec::with_capacity(pages.len());
    let mut placed: Vec<Vec<Option<(usize, CellPlacement)>>> = Vec::with_capacity(pages.len());
    let mut moved = Vec::new();
    for (page, entries) in pages.iter().enumerate() {
        let (cells, page_moved) = resolve_page(entries);
        let mut taken = Occupancy::new();
        cells.iter().flatten().for_each(|cell| taken.take(*cell));
        occupancy.push(taken);
        moved.extend(
            page_moved
                .into_iter()
                .filter(|index| cells[*index].is_some())
                .map(|index| (page, index)),
        );
        placed.push(cells.into_iter().map(|cell| cell.map(|cell| (page, cell))).collect());
    }
    let mut spilled = Vec::new();
    for page in 0..pages.len() {
        for index in 0..pages[page].len() {
            if placed[page][index].is_some() {
                continue;
            }
            let footprint = held_on_grid(pages[page][index].footprint.cells());
            let mut target = page + 1;
            // An empty page holds any footprint held on the grid, so a page
            // just added always takes it; the origin of that page is the
            // answer for nothing that reaches here, and keeps the loop bound.
            let cell = loop {
                let added = target >= occupancy.len();
                if added {
                    occupancy.push(Occupancy::new());
                }
                match occupancy[target].first(footprint) {
                    Some(cell) => {
                        occupancy[target].take(cell);
                        break cell;
                    }
                    None if added => {
                        debug_assert!(false, "an empty page refused a footprint held on the grid");
                        break at((0, 0), footprint);
                    }
                    None => target += 1,
                }
            };
            placed[page][index] = Some((target, cell));
            spilled.push((page, index));
        }
    }
    LayoutCells {
        placed: placed
            .into_iter()
            .map(|cells| cells.into_iter().flatten().collect())
            .collect(),
        pages: occupancy.len(),
        moved,
        spilled,
    }
}

/// A footprint cut to the grid: one wider or taller than a page is read as
/// the whole width or height.
fn held_on_grid((columns, rows): (u32, u32)) -> (u32, u32) {
    (columns.clamp(1, GRID_COLUMNS), rows.clamp(1, GRID_ROWS))
}

/// `items`, page by page, sent to the page each shows on with its cell:
/// every page's own items first, in order, then those arriving from earlier
/// pages, in the order they arrived.
pub fn distribute<Item>(
    items: Vec<Vec<Item>>,
    cells: &LayoutCells,
) -> Vec<Vec<(Item, CellPlacement)>> {
    let mut pages: Vec<Vec<(Item, CellPlacement)>> = (0..cells.pages).map(|_| Vec::new()).collect();
    let mut arriving: Vec<(usize, usize, Item)> = Vec::new();
    for (page, page_items) in items.into_iter().enumerate() {
        for (index, item) in page_items.into_iter().enumerate() {
            let (to, cell) = cells.placed[page][index];
            if to == page {
                pages[to].push((item, cell));
            } else {
                arriving.push((page, index, item));
            }
        }
    }
    for (page, index, item) in arriving {
        let (to, cell) = cells.placed[page][index];
        pages[to].push((item, cell));
    }
    pages
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{distribute, resolve_pages};
    use crate::config::start::footprint::Footprint;
    use crate::config::start::grid::{Wanted, inside};
    use crate::config::start::size::TileSize;

    fn large(column: u32, row: u32) -> Wanted {
        Wanted {
            footprint: TileSize::Large.footprint(),
            cell: Some((column, row)),
            yields: false,
        }
    }

    fn medium(cell: Option<(u32, u32)>) -> Wanted {
        Wanted {
            footprint: TileSize::Medium.footprint(),
            cell,
            yields: false,
        }
    }

    #[test]
    fn a_footprint_past_the_grid_ends_on_a_page_of_its_own_never_in_a_loop() {
        let huge = |columns, rows, cell| Wanted {
            footprint: Footprint::new(columns, rows),
            cell,
            yields: false,
        };
        let pages = vec![vec![
            medium(Some((0, 0))),
            huge(12, 9, Some((0, 0))),
            huge(u32::MAX, u32::MAX, None),
            huge(0, 0, Some((3, 3))),
        ]];
        let cells = resolve_pages(&pages);
        assert_eq!(cells.placed[0].len(), 4, "every item placed");
        assert!(cells.placed.iter().flatten().all(|(_, cell)| inside(*cell)));
        assert_eq!(cells.pages, 3, "each whole-page item on a page of its own");
        let rows_nine = &cells.placed[0][1];
        assert_eq!((rows_nine.1.columns, rows_nine.1.rows), (12, 8));
    }

    fn full_page() -> Vec<Wanted> {
        (0..6).map(|index| large((index % 3) * 4, (index / 3) * 4)).collect()
    }

    #[test]
    fn what_has_no_room_goes_to_the_next_page_with_room_never_below_the_grid() {
        let mut first = full_page();
        first.push(medium(None));
        let pages = vec![first, full_page(), vec![medium(Some((0, 0)))]];
        let cells = resolve_pages(&pages);
        assert_eq!(cells.placed[0][6].0, 2, "past the second full page");
        assert_eq!((cells.placed[0][6].1.column, cells.placed[0][6].1.row), (2, 0));
        assert_eq!(cells.spilled, vec![(0, 6)]);
        assert_eq!(cells.pages, 3);
        assert!(cells.placed.iter().flatten().all(|(_, cell)| inside(*cell)));
    }

    #[test]
    fn with_no_page_to_take_it_a_page_past_the_last_shows_it() {
        let mut only = full_page();
        only.push(medium(Some((0, 0))));
        only.push(medium(None));
        let cells = resolve_pages(&[only]);
        assert_eq!(cells.pages, 2);
        assert_eq!(cells.first_landing(), Some(1));
        let landed: Vec<(usize, (u32, u32))> = cells.placed[0][6..]
            .iter()
            .map(|(page, cell)| (*page, (cell.column, cell.row)))
            .collect();
        assert_eq!(landed, [(1, (0, 0)), (1, (2, 0))]);
        let shown = distribute(vec![(0..8).collect::<Vec<usize>>()], &cells);
        assert_eq!(shown[1].iter().map(|(item, _)| *item).collect::<Vec<_>>(), [6, 7]);
    }

    #[test]
    fn a_page_keeps_its_own_items_first_and_takes_arrivals_after_them() {
        let mut first = full_page();
        first.push(medium(None));
        let pages = vec![first, vec![medium(None)]];
        let cells = resolve_pages(&pages);
        let shown = distribute(vec![(0..7).collect(), vec![100]], &cells);
        let second: Vec<usize> = shown[1].iter().map(|(item, _)| *item).collect();
        assert_eq!(second, [100, 6]);
    }
}
