//! Start's freeform grids: where each item sits on a grid of cells, by the
//! top-left cell it is anchored at. A page is a 12 x 12 grid; a tab of a tab
//! panel is a grid as wide as its panel and a row shorter, so every rule here
//! takes the grid's size as data. A grid whose records name no cell keeps
//! the ordered flow, so a layout from before cells existed shows as it
//! always did, and nothing is written until it is edited. On a grid that
//! names cells, each record takes its cell in order, a `config.ini`
//! launcher's tile only after every other, so a returning launcher never
//! takes the place of a tile the person put there; one that falls outside
//! the grid or on a cell already held moves to the nearest free place, and
//! records with no cell take the first free place, row by row. What finds no
//! place on its page goes on to a later one (`grid_pages`). Dropping a tile
//! on others pushes each covered tile to the nearest free place from its own
//! anchor, the largest first, or swaps them into the place the tile left, or
//! refuses. Every choice breaks ties by row, then by column, so the same
//! layout always lands the same way.

// -- Crate Imports --
use super::flow::{CellPlacement, flow_cells};
use super::footprint::Footprint;

pub use super::occupancy::{GridBounds, PAGE_GRID};
pub(in crate::config::start) use super::occupancy::Occupancy;

/// A tile's top-left cell: its column and its row, from 0.
pub type Anchor = (u32, u32);

/// A grid item as its record places it: its footprint, the cell it names,
/// and whether it yields that cell to every other item (a launcher's tile).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub footprint: Footprint,
    pub cell: Option<Anchor>,
    pub yields: bool,
}

/// A footprint at an anchor.
pub fn at((column, row): Anchor, (columns, rows): (u32, u32)) -> CellPlacement {
    CellPlacement {
        column,
        row,
        columns,
        rows,
    }
}

/// Whether every cell of `placed` is on a page's grid.
pub fn on_grid(placed: CellPlacement) -> bool {
    PAGE_GRID.holds(placed)
}

/// Where each of a grid's items sits, in order, or `None` for one with no
/// room on the grid; and the items that moved off a cell they named
/// (outside the grid, or taken), by their place in the list. A grid naming
/// no cell flows.
pub fn resolve_cells(bounds: GridBounds, entries: &[Wanted]) -> (Vec<Option<CellPlacement>>, Vec<usize>) {
    if bounds.columns == 0 || bounds.rows == 0 {
        return (vec![None; entries.len()], Vec::new());
    }
    if entries.iter().all(|entry| entry.cell.is_none()) {
        let footprints: Vec<(u32, u32)> = entries.iter().map(|entry| entry.footprint.cells()).collect();
        let cells = flow_cells(&footprints, bounds.columns)
            .into_iter()
            .map(|cell| bounds.holds(cell).then_some(cell))
            .collect();
        return (cells, Vec::new());
    }
    let mut occupancy = Occupancy::new(bounds);
    let mut placed: Vec<Option<CellPlacement>> = vec![None; entries.len()];
    let mut moved = Vec::new();
    for yielding in [false, true] {
        for (index, entry) in entries.iter().enumerate() {
            let Some(anchor) = entry.cell.filter(|_| entry.yields == yielding) else {
                continue;
            };
            let wanted = at(anchor, entry.footprint.cells());
            if occupancy.fits(wanted) {
                occupancy.take(wanted);
                placed[index] = Some(wanted);
            } else {
                moved.push(index);
            }
        }
    }
    moved.sort_unstable();
    for index in moved.iter().copied() {
        let entry = entries[index];
        let wanted = bounds.kept_inside(entry.cell.unwrap_or((0, 0)), entry.footprint.cells());
        if let Some(found) = occupancy.nearest(entry.footprint.cells(), wanted) {
            occupancy.take(found);
            placed[index] = Some(found);
        }
    }
    for (index, entry) in entries.iter().enumerate() {
        if entry.cell.is_none() {
            if let Some(found) = occupancy.first(entry.footprint.cells()) {
                occupancy.take(found);
                placed[index] = Some(found);
            }
        }
    }
    (placed, moved)
}

/// The first free place for a footprint among `placed`, row by row.
pub fn first_free(bounds: GridBounds, placed: &[CellPlacement], footprint: (u32, u32)) -> Option<Anchor> {
    let mut occupancy = Occupancy::new(bounds);
    placed.iter().for_each(|cell| occupancy.take(*cell));
    occupancy
        .first(footprint)
        .map(|found| (found.column, found.row))
}

/// The free anchor nearest `wanted` for a footprint among `placed`, ties to
/// the upper, then the left one.
pub fn nearest_free(
    bounds: GridBounds,
    placed: &[CellPlacement],
    footprint: (u32, u32),
    wanted: Anchor,
) -> Option<Anchor> {
    let mut occupancy = Occupancy::new(bounds);
    placed.iter().for_each(|cell| occupancy.take(*cell));
    occupancy
        .nearest(footprint, wanted)
        .map(|found| (found.column, found.row))
}

/// `others` after `dropped` lands at its anchor: each one it covers moves to
/// the nearest free place from its own anchor, the largest first, then in
/// reading order; the rest stay. `None` when `dropped` leaves the grid or a
/// covered one has nowhere to go.
pub fn push_aside(
    bounds: GridBounds,
    others: &[CellPlacement],
    dropped: CellPlacement,
) -> Option<Vec<CellPlacement>> {
    let mut occupancy = around(bounds, others, dropped)?;
    let mut covered: Vec<usize> = (0..others.len())
        .filter(|index| overlap(others[*index], dropped))
        .collect();
    covered.sort_by_key(|index| {
        let cell = others[*index];
        (
            std::cmp::Reverse(cell.columns * cell.rows),
            cell.row,
            cell.column,
        )
    });
    let mut result = others.to_vec();
    for index in covered {
        let cell = others[index];
        let found = occupancy.nearest((cell.columns, cell.rows), (cell.column, cell.row))?;
        occupancy.take(found);
        result[index] = found;
    }
    Some(result)
}

/// `others` after `dropped` lands, the tile coming from `vacated` on the
/// same page: pushed aside, or else the tiles it covers moved together by
/// the step from `dropped` to `vacated`, a swap into the place it left.
/// `None` when neither leaves every tile on free cells.
pub fn make_room(
    bounds: GridBounds,
    others: &[CellPlacement],
    dropped: CellPlacement,
    vacated: Option<CellPlacement>,
) -> Option<Vec<CellPlacement>> {
    push_aside(bounds, others, dropped).or_else(|| swap_into(bounds, others, dropped, vacated?))
}

/// The tiles `dropped` covers, each shifted by the step from `dropped` to
/// `vacated`, when every one lands inside the grid on free cells.
fn swap_into(
    bounds: GridBounds,
    others: &[CellPlacement],
    dropped: CellPlacement,
    vacated: CellPlacement,
) -> Option<Vec<CellPlacement>> {
    let mut occupancy = around(bounds, others, dropped)?;
    let shift = |value: u32, from: u32, to: u32| {
        u32::try_from(i64::from(value) + i64::from(to) - i64::from(from)).ok()
    };
    let mut result = others.to_vec();
    for (index, cell) in others.iter().enumerate() {
        if !overlap(*cell, dropped) {
            continue;
        }
        let moved = CellPlacement {
            column: shift(cell.column, dropped.column, vacated.column)?,
            row: shift(cell.row, dropped.row, vacated.row)?,
            ..*cell
        };
        if !occupancy.fits(moved) {
            return None;
        }
        occupancy.take(moved);
        result[index] = moved;
    }
    Some(result)
}

/// The cells `dropped` takes and those of the `others` it does not cover;
/// `None` when `dropped` leaves the grid.
fn around(bounds: GridBounds, others: &[CellPlacement], dropped: CellPlacement) -> Option<Occupancy> {
    if !bounds.holds(dropped) {
        return None;
    }
    let mut occupancy = Occupancy::new(bounds);
    occupancy.take(dropped);
    for cell in others.iter().filter(|cell| !overlap(**cell, dropped)) {
        occupancy.take(*cell);
    }
    Some(occupancy)
}

/// Whether two placements share a cell.
pub fn overlap(first: CellPlacement, second: CellPlacement) -> bool {
    first.column < second.column.saturating_add(second.columns)
        && second.column < first.column.saturating_add(first.columns)
        && first.row < second.row.saturating_add(second.rows)
        && second.row < first.row.saturating_add(first.rows)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Anchor, GridBounds, Wanted, at, overlap, resolve_cells};
    use crate::config::start::flow::{CellPlacement, flow_cells};
    use crate::config::start::size::TileSize;

    /// The rules take a grid's size as data; these cases sit on a page as a
    /// screen of eight rows shows it.
    const PAGE: GridBounds = GridBounds { columns: 12, rows: 8 };

    fn resolve_page(entries: &[Wanted]) -> (Vec<Option<CellPlacement>>, Vec<usize>) {
        resolve_cells(PAGE, entries)
    }

    fn inside(placed: CellPlacement) -> bool {
        PAGE.holds(placed)
    }

    fn push_aside(others: &[CellPlacement], dropped: CellPlacement) -> Option<Vec<CellPlacement>> {
        super::push_aside(PAGE, others, dropped)
    }

    fn make_room(
        others: &[CellPlacement],
        dropped: CellPlacement,
        vacated: Option<CellPlacement>,
    ) -> Option<Vec<CellPlacement>> {
        super::make_room(PAGE, others, dropped, vacated)
    }

    fn first_free(placed: &[CellPlacement], footprint: (u32, u32)) -> Option<Anchor> {
        super::first_free(PAGE, placed, footprint)
    }

    #[test]
    fn a_smaller_grid_holds_only_its_own_cells_and_never_spins() {
        let tab = GridBounds { columns: 6, rows: 3 };
        let entries = [
            wanted(TileSize::Large, Some((0, 0))),
            wanted(TileSize::Medium, Some((4, 0))),
            wanted(TileSize::Medium, None),
        ];
        let (cells, _) = resolve_cells(tab, &entries);
        assert_eq!(cells[0], None, "4 rows do not fit 3");
        assert_eq!(cells[1].map(|cell| (cell.column, cell.row)), Some((4, 0)));
        assert_eq!(cells[2].map(|cell| (cell.column, cell.row)), Some((0, 0)));
        assert!(cells.iter().flatten().all(|cell| tab.holds(*cell)));
        let flowing = [wanted(TileSize::Wide, None), wanted(TileSize::Wide, None)];
        let (flowed, _) = resolve_cells(tab, &flowing);
        assert_eq!(flowed[1], None, "the second wide tile wraps below the third row");
        let empty = GridBounds { columns: 0, rows: 0 };
        assert_eq!(resolve_cells(empty, &flowing).0, vec![None, None]);
        assert_eq!(super::first_free(tab, &[], (12, 1)), None);
        assert_eq!(tab.kept_inside((9, 9), (2, 2)), (4, 1));
    }

    const SIZES: [TileSize; 4] = [
        TileSize::Small,
        TileSize::Medium,
        TileSize::Wide,
        TileSize::Large,
    ];

    fn next(seed: &mut u32) -> u32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        *seed
    }

    fn wanted(size: TileSize, cell: Option<Anchor>) -> Wanted {
        Wanted {
            footprint: size.footprint(),
            cell,
            yields: false,
        }
    }

    fn no_overlaps(cells: &[CellPlacement]) -> bool {
        cells.iter().enumerate().all(|(index, cell)| {
            cells[index + 1..]
                .iter()
                .all(|other| !overlap(*cell, *other))
        })
    }

    #[test]
    fn a_page_naming_no_cell_flows_as_it_always_did() {
        let entries: Vec<Wanted> = [TileSize::Wide, TileSize::Small, TileSize::Large]
            .into_iter()
            .map(|size| wanted(size, None))
            .collect();
        let footprints: Vec<(u32, u32)> = entries.iter().map(|entry| entry.footprint.cells()).collect();
        let (cells, moved) = resolve_page(&entries);
        let flowed: Vec<Option<CellPlacement>> =
            flow_cells(&footprints, 12).into_iter().map(Some).collect();
        assert_eq!(cells, flowed);
        assert!(moved.is_empty());
    }

    #[test]
    fn a_clash_or_a_cell_off_the_grid_moves_the_later_record_to_the_nearest_free_place() {
        let entries = [
            wanted(TileSize::Medium, Some((4, 2))),
            wanted(TileSize::Medium, Some((5, 2))),
            wanted(TileSize::Medium, Some((11, 7))),
            wanted(TileSize::Small, None),
        ];
        let (cells, moved) = resolve_page(&entries);
        let cells: Vec<CellPlacement> = cells.into_iter().flatten().collect();
        assert_eq!(moved, vec![1, 2]);
        assert_eq!((cells[0].column, cells[0].row), (4, 2));
        assert_eq!(
            (cells[1].column, cells[1].row),
            (6, 2),
            "the nearest free anchor to 5,2, ties to the upper then the left"
        );
        assert_eq!((cells[2].column, cells[2].row), (10, 6));
        assert_eq!(
            (cells[3].column, cells[3].row),
            (0, 0),
            "no cell: the first free one"
        );
        assert!(no_overlaps(&cells) && cells.iter().all(|cell| inside(*cell)));
        assert_eq!(resolve_page(&entries).1, moved, "the same file lands the same way");
    }

    #[test]
    fn a_cell_far_off_the_grid_is_measured_from_where_it_is_kept_inside() {
        // Kept inside, 30,0 is 10,0, taken: the nearest free anchors to 10,0
        // are 8,0 and 10,2, and the upper one wins.
        let entries = [
            wanted(TileSize::Medium, Some((10, 0))),
            wanted(TileSize::Medium, Some((30, 0))),
        ];
        let cell = resolve_page(&entries).0[1].expect("placed");
        assert_eq!((cell.column, cell.row), (8, 0));
    }

    #[test]
    fn a_launcher_yields_its_cell_to_a_tile_the_person_put_there() {
        let launcher = Wanted {
            footprint: TileSize::Medium.footprint(),
            cell: Some((0, 0)),
            yields: true,
        };
        let entries = [launcher, wanted(TileSize::Medium, Some((0, 0)))];
        let (cells, moved) = resolve_page(&entries);
        assert_eq!(cells[1].map(|cell| (cell.column, cell.row)), Some((0, 0)));
        assert_ne!(cells[0].map(|cell| (cell.column, cell.row)), Some((0, 0)));
        assert_eq!(moved, vec![0]);
    }

    #[test]
    fn a_full_page_leaves_what_has_no_room_unplaced() {
        let mut entries: Vec<Wanted> = (0..6)
            .map(|index| wanted(TileSize::Large, Some(((index % 3) * 4, (index / 3) * 4))))
            .collect();
        entries.push(wanted(TileSize::Small, None));
        let (cells, _) = resolve_page(&entries);
        assert!(cells[..6].iter().all(Option::is_some));
        assert_eq!(cells[6], None);
    }

    #[test]
    fn a_huge_cell_never_overflows_the_arithmetic() {
        let huge = at((u32::MAX, u32::MAX - 1), (2, 2));
        assert!(!inside(huge));
        assert!(!overlap(huge, at((0, 0), (2, 2))));
        let entries = [wanted(TileSize::Medium, Some((u32::MAX, 0)))];
        let (cells, moved) = resolve_page(&entries);
        assert!(cells[0].is_some_and(inside));
        assert_eq!(moved, vec![0]);
    }

    #[test]
    fn pushing_aside_never_overlaps_stays_on_the_grid_lands_the_drop_and_is_repeatable() {
        let mut seed = 0x1234_5678_u32;
        for _ in 0..600 {
            let entries: Vec<Wanted> = (0..(next(&mut seed) % 12))
                .map(|_| wanted(SIZES[(next(&mut seed) % 4) as usize], None))
                .collect();
            let others: Vec<CellPlacement> = resolve_page(&entries).0.into_iter().flatten().collect();
            let size = SIZES[(next(&mut seed) % 4) as usize].cells();
            let anchor = (next(&mut seed) % 12, next(&mut seed) % 8);
            let dropped = at(anchor, size);
            let Some(pushed) = push_aside(&others, dropped) else {
                assert!(
                    !inside(dropped) || others.iter().any(|cell| overlap(*cell, dropped)),
                    "a refusal only when the drop leaves the grid or covers a tile"
                );
                continue;
            };
            let mut all = pushed.clone();
            all.push(dropped);
            assert!(no_overlaps(&all), "{all:?}");
            assert!(all.iter().all(|cell| inside(*cell)));
            for (before, after) in others.iter().zip(&pushed) {
                if !overlap(*before, dropped) {
                    assert_eq!(before, after, "a tile the drop does not cover stays");
                }
                assert_eq!((before.columns, before.rows), (after.columns, after.rows));
            }
            assert_eq!(push_aside(&others, dropped), Some(pushed));
        }
    }

    #[test]
    fn a_covered_tile_goes_to_the_free_place_nearest_its_own_anchor() {
        let others = [at((0, 0), (2, 2)), at((2, 0), (2, 2))];
        let pushed = push_aside(&others, at((2, 0), (2, 2))).expect("room");
        assert_eq!(pushed[0], others[0]);
        assert_eq!((pushed[1].column, pushed[1].row), (4, 0));
        let full: Vec<CellPlacement> = (0..24)
            .map(|index| at(((index % 6) * 2, (index / 6) * 2), (2, 2)))
            .collect();
        assert_eq!(
            push_aside(&full[1..], at((0, 0), (2, 2))).map(|_| ()),
            Some(())
        );
        assert_eq!(
            push_aside(&full[1..], at((0, 0), (4, 2))),
            None,
            "no room: refused"
        );
        assert_eq!(first_free(&full[1..], (2, 2)), Some((0, 0)));
        assert_eq!(first_free(&full, (1, 1)), None);
    }

    #[test]
    fn the_largest_covered_tile_is_placed_first_so_both_find_room() {
        // After a drop over 9,0 to 11,1, the free cells are a 2 x 2 hole at
        // 10,3 and one cell at 0,7. The small tile, placed first, would take
        // the hole's corner and leave the medium nowhere.
        let medium = at((10, 0), (2, 2));
        let small = at((9, 0), (1, 1));
        let mut others = vec![medium, small];
        for row in 0..8 {
            for column in 0..12 {
                let dropped_area = (9..12).contains(&column) && row < 2;
                let hole = (10..12).contains(&column) && (3..5).contains(&row);
                if !dropped_area && !hole && (column, row) != (0, 7) {
                    others.push(at((column, row), (1, 1)));
                }
            }
        }
        let pushed = push_aside(&others, at((9, 0), (3, 2))).expect("both find room");
        assert_eq!((pushed[0].column, pushed[0].row), (10, 3));
        assert_eq!((pushed[1].column, pushed[1].row), (0, 7));
    }

    #[test]
    fn a_full_page_swaps_the_covered_tile_into_the_place_the_drop_left() {
        let full: Vec<CellPlacement> = (0..24)
            .map(|index| at(((index % 6) * 2, (index / 6) * 2), (2, 2)))
            .collect();
        // T0 moves one footprint right, onto T1: T1 takes T0's place.
        let others = &full[1..];
        let dropped = at((2, 0), (2, 2));
        let moved = make_room(others, dropped, Some(full[0])).expect("swapped");
        assert_eq!((moved[0].column, moved[0].row), (0, 0));
        // Down by one cell: no swap fits, so the drop is refused.
        assert_eq!(make_room(others, at((0, 1), (2, 2)), Some(full[0])), None);
    }

    #[test]
    fn a_swap_keeps_together_what_pushing_aside_would_split_up() {
        let placed = [
            (0, 0, 2, 2),
            (2, 0, 4, 2),
            (6, 0, 2, 2),
            (8, 0, 4, 4),
            (0, 2, 1, 1),
            (1, 2, 2, 2),
            (3, 2, 2, 2),
            (5, 2, 2, 2),
            (7, 2, 1, 1),
            (0, 3, 1, 1),
            (7, 3, 1, 1),
            (0, 4, 2, 2),
            (2, 4, 4, 2),
            (6, 4, 2, 2),
            (8, 4, 4, 2),
            (4, 6, 4, 2),
            (8, 6, 4, 2),
        ];
        let others: Vec<CellPlacement> = placed
            .iter()
            .map(|&(column, row, columns, rows)| CellPlacement {
                column,
                row,
                columns,
                rows,
            })
            .collect();
        // A wide tile from the bottom left lands on the two mediums at (1, 2)
        // and (3, 2). The nearest free place splits the gap it left, so only
        // moving both together by the same step fits them.
        let vacated = at((0, 6), (4, 2));
        let dropped = at((1, 2), (4, 2));
        assert_eq!(push_aside(&others, dropped), None);
        let moved = make_room(&others, dropped, Some(vacated)).expect("swapped");
        assert_eq!((moved[5].column, moved[5].row), (0, 6));
        assert_eq!((moved[6].column, moved[6].row), (2, 6));
    }
}
