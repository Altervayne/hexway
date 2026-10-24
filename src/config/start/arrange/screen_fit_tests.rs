//! Tiles keep their place on a screen of fewer rows: the fitting itself (an
//! item in the shown rows exactly at home, nothing overlapping, a tall one
//! folding, a page added past the last); an item in a row the screen lacks
//! never written by an edit that leaves it there, and written at home when
//! its flowing page starts naming cells; a page shown only for such items
//! never written; an edit placing within the shown rows; and moving such an
//! item writing it where it lands.
#[cfg(test)]
mod tests {
    use crate::config::settings::{SettingsStore, StoreOperation};
    use crate::config::start::flow::CellPlacement;
    use crate::config::start::grid::{GridBounds, Occupancy};
    use crate::config::start::screen_fit::{cut_to_rows, fit_to_rows};
    use crate::config::start::{
        IdSource, ItemAddress, LayoutEdit, StartLayout, TileTarget, arrange_shown, fit_layout, resolve_start_layout,
    };

    struct Counter(u64);

    impl IdSource for Counter {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    fn store(text: &str) -> SettingsStore {
        SettingsStore::from_bytes(Some(text.as_bytes()), &mut Vec::new()).expect("decodes")
    }

    fn tile(id: &str, page: &str, order: usize, column: u32, row: u32) -> String {
        format!(
            "[tile.{id}]\nparent = page.{page}\norder = {order}\nsize = medium\n\
             target = app:{id}!App\nlabel = {id}\ncol = {column}\nrow = {row}\n"
        )
    }

    /// Page one holds `a` and `c`, and `b` on rows 10 and 11; page two `d`.
    fn two_pages() -> String {
        let mut text = String::from("[page.p1]\norder = 1\n[page.p2]\norder = 2\n");
        text.push_str(&tile("a", "p1", 1, 0, 0));
        text.push_str(&tile("c", "p1", 2, 4, 4));
        text.push_str(&tile("b", "p1", 3, 0, 10));
        text.push_str(&tile("d", "p2", 1, 0, 0));
        text
    }

    fn shown(store: &SettingsStore, rows: u32) -> StartLayout {
        fit_layout(resolve_start_layout(store.start(), &[]), rows).layout
    }

    fn address(layout: &StartLayout, record: &str) -> ItemAddress {
        let (page, index) = layout
            .pages
            .iter()
            .enumerate()
            .find_map(|(page, shown)| {
                let index = shown.items.iter().position(|item| item.record() == Some(record))?;
                Some((page, index))
            })
            .expect("shown");
        ItemAddress {
            page,
            index,
            tab: None,
            folder_index: None,
            record: Some(record.to_owned()),
        }
    }

    fn operations(store: &SettingsStore, edit: &LayoutEdit, rows: u32) -> Vec<StoreOperation> {
        arrange_shown(store.start(), &[], edit, rows, &mut Counter(0), &[], &|_| None)
            .expect("the edit applies")
            .operations
    }

    fn touches(operations: &[StoreOperation], section: &str) -> bool {
        operations.iter().any(|operation| match operation {
            StoreOperation::SetKey { section: set, .. } | StoreOperation::RemoveKey { section: set, .. } => {
                set == section
            }
            StoreOperation::RemoveRecord { section: removed } => removed == section,
            _ => false,
        })
    }

    fn after(store: &SettingsStore, operations: &[StoreOperation]) -> SettingsStore {
        store.with_operations(operations).expect("applies").0
    }

    #[test]
    fn a_tile_past_the_shown_rows_visits_the_next_page_and_keeps_its_home() {
        let start = store(&two_pages());
        let eight = fit_layout(resolve_start_layout(start.start(), &[]), 8);
        assert_eq!((eight.layout.notice.fitted, eight.layout.notice.fitted_on), (1, Some(1)));
        let visitor = address(&eight.layout, "tile.b");
        assert_eq!(visitor.page, 1, "on the next page");
        let home = eight.homes[visitor.page][visitor.index].expect("its home");
        assert_eq!((home.page, home.row, home.rows), (0, 10, 2));
        let twelve = shown(&start, 12);
        assert_eq!(address(&twelve, "tile.b").page, 0, "home again on twelve rows");
    }

    #[test]
    fn an_edit_elsewhere_never_writes_a_visiting_tile() {
        let start = store(&two_pages());
        let eight = shown(&start, 8);
        let rename = LayoutEdit::RenameItem {
            item: address(&eight, "tile.c"),
            name: "Renamed".to_owned(),
        };
        let renamed = operations(&start, &rename, 8);
        assert!(touches(&renamed, "tile.c"));
        assert!(!touches(&renamed, "tile.b"), "{renamed:#?}");
        let pin = LayoutEdit::Pin {
            target: TileTarget::App("Pinned!App".to_owned()),
            target_path: None,
            label: "Pinned".to_owned(),
            page: 1,
            cell: None,
        };
        let pinned = operations(&start, &pin, 8);
        assert!(!touches(&pinned, "tile.b"), "{pinned:#?}");
        let back = shown(&after(&start, &pinned), 12);
        assert_eq!(address(&back, "tile.b").page, 0, "still home");
        let inserted = pinned.iter().find_map(|operation| match operation {
            StoreOperation::InsertRecord { lines, .. } if lines.iter().any(|line| line.contains("Pinned")) => {
                Some(lines.clone())
            }
            _ => None,
        });
        let inserted = inserted.expect("the pinned tile");
        let row: u32 = inserted
            .iter()
            .find_map(|line| line.strip_prefix("row = "))
            .and_then(|row| row.parse().ok())
            .expect("its row");
        assert!(row + 2 <= 8, "placed within the shown rows: {inserted:?}");
    }

    #[test]
    fn a_visiting_tile_its_person_moves_is_written_where_it_lands() {
        let start = store(&two_pages());
        let eight = shown(&start, 8);
        let place = LayoutEdit::Place {
            item: address(&eight, "tile.b"),
            page: 1,
            cell: Some((6, 2)),
        };
        let placed = operations(&start, &place, 8);
        let moved = after(&start, &placed);
        let twelve = shown(&moved, 12);
        let at = address(&twelve, "tile.b");
        let cell = twelve.pages[at.page].cells[at.index];
        assert_eq!((at.page, cell.column, cell.row), (1, 6, 2));
    }

    #[test]
    fn an_address_start_shows_names_its_item_only_in_the_rows_it_shows() {
        let start = store(&two_pages());
        let eight = shown(&start, 8);
        let visitor = address(&eight, "tile.b");
        let unlabel = LayoutEdit::RenameItem { item: visitor.clone(), name: String::new() };
        let full = arrange_shown(start.start(), &[], &unlabel, 12, &mut Counter(0), &[], &|_| None);
        assert!(full.is_err(), "on the stored grid the address is stale");
        let renamed = operations(&start, &unlabel, 8);
        assert!(touches(&renamed, "tile.b"), "{renamed:#?}");
        let pin = LayoutEdit::Pin {
            target: TileTarget::Routine("r".to_owned()),
            target_path: None,
            label: String::new(),
            page: visitor.page,
            cell: None,
        };
        let pinned = shown(&after(&start, &operations(&start, &pin, 8)), 8);
        let tile = address(&pinned, "tile.00000001");
        let cell = pinned.pages[tile.page].cells[tile.index];
        assert!(tile.page == visitor.page && cell.row + cell.rows <= 8, "{cell:?} on page {}", tile.page);
    }

    /// Every tile's page and cell, by record.
    fn places(layout: &StartLayout) -> Vec<(String, usize, (u32, u32))> {
        let mut found = Vec::new();
        for (page, shown) in layout.pages.iter().enumerate() {
            for (item, cell) in shown.items.iter().zip(&shown.cells) {
                found.push((item.record().unwrap_or_default().to_owned(), page, (cell.column, cell.row)));
            }
        }
        found.sort();
        found
    }

    #[test]
    fn undocked_an_edit_that_writes_a_flowing_page_writes_its_visitors_home_too() {
        // 26 mediums with no cells: on eight rows the last two visit.
        let mut text = String::from("[page.p1]\norder = 1\n");
        for index in 0..26 {
            text.push_str(&format!(
                "[tile.t{index}]\nparent = page.p1\norder = {}\nsize = medium\ntarget = app:T{index}!App\nlabel = T{index}\n",
                index + 1
            ));
        }
        let start = store(&text);
        let docked = places(&shown(&start, 12));
        let eight = shown(&start, 8);
        assert_eq!(address(&eight, "tile.t24").page, 1, "it visits");
        let unpin = LayoutEdit::Remove { item: address(&eight, "tile.t0") };
        let unpinned = after(&start, &operations(&start, &unpin, 8));
        let redocked = places(&shown(&unpinned, 12));
        let expected: Vec<_> = docked.into_iter().filter(|(record, _, _)| record != "tile.t0").collect();
        assert_eq!(redocked, expected, "every tile is home");
    }

    #[test]
    fn a_page_shown_only_for_visitors_is_never_written() {
        let mut text = String::from("[page.p1]\norder = 1\n");
        text.push_str(&tile("a", "p1", 1, 0, 0));
        text.push_str(&tile("b", "p1", 2, 0, 10));
        let start = store(&text);
        let eight = shown(&start, 8);
        assert_eq!(eight.pages.len(), 2, "a page added for the visitor");
        let rename = LayoutEdit::RenameItem {
            item: address(&eight, "tile.a"),
            name: "Renamed".to_owned(),
        };
        let renamed = operations(&start, &rename, 8);
        let new_page = renamed
            .iter()
            .any(|operation| matches!(operation, StoreOperation::InsertRecord { section, .. } if section.starts_with("page.")));
        assert!(!new_page, "{renamed:#?}");
        assert!(!touches(&renamed, "tile.b"));
    }

    // ###############
    // # The fitting #
    // ###############

    fn cell(column: u32, row: u32, columns: u32, rows: u32) -> CellPlacement {
        CellPlacement {
            column,
            row,
            columns,
            rows,
        }
    }

    /// A home page of four tab panels three rows tall down the left, tiles on
    /// the right, a large tile at row 8 and two mediums at rows 8 and 10;
    /// then a page of three tiles and a page with a 12-row panel.
    fn home() -> Vec<Vec<CellPlacement>> {
        vec![
            vec![
                cell(0, 0, 6, 3),
                cell(0, 3, 6, 3),
                cell(0, 6, 6, 3),
                cell(0, 9, 6, 3),
                cell(6, 0, 6, 1),
                cell(6, 1, 4, 2),
                cell(10, 1, 2, 2),
                cell(6, 3, 2, 2),
                cell(8, 3, 2, 2),
                cell(10, 3, 2, 2),
                cell(6, 5, 4, 2),
                cell(10, 5, 1, 1),
                cell(11, 5, 1, 1),
                cell(10, 6, 1, 1),
                cell(11, 6, 1, 1),
                cell(6, 7, 6, 1),
                cell(6, 8, 4, 4),
                cell(10, 8, 2, 2),
                cell(10, 10, 2, 2),
            ],
            vec![cell(0, 0, 2, 2), cell(2, 0, 2, 2), cell(4, 0, 4, 2)],
            vec![cell(0, 0, 6, 12), cell(6, 0, 2, 2), cell(8, 0, 2, 2)],
        ]
    }

    #[test]
    fn twelve_rows_is_the_identity() {
        let pages = home();
        let fit = fit_to_rows(&pages, 12);
        assert_eq!(fit.visiting_count(), 0);
        assert_eq!(fit.cells.pages, 3);
        for (page, cells) in pages.iter().enumerate() {
            let shown: Vec<(usize, CellPlacement)> = cells.iter().map(|cell| (page, *cell)).collect();
            assert_eq!(fit.cells.placed[page], shown);
        }
    }

    #[test]
    fn on_ten_rows_three_items_visit_page_two_and_on_eight_five_do() {
        let ten = fit_to_rows(&home(), 10);
        assert_eq!((ten.visiting_count(), ten.first_visited()), (3, Some(1)));
        let eight = fit_to_rows(&home(), 8);
        assert_eq!(eight.visiting_count(), 5);
    }

    #[test]
    fn an_item_inside_the_shown_rows_shows_exactly_at_home_and_every_item_shows_once() {
        let pages = home();
        for rows in 1..=12 {
            let fit = fit_to_rows(&pages, rows);
            for (page, cells) in pages.iter().enumerate() {
                assert_eq!(fit.cells.placed[page].len(), cells.len(), "every item placed, {rows} rows");
                for (index, home) in cells.iter().enumerate() {
                    if home.row + home.rows <= rows {
                        assert_eq!(fit.cells.placed[page][index], (page, *home), "{rows} rows");
                        assert!(!fit.visiting[page][index]);
                    }
                }
            }
        }
    }

    #[test]
    fn shown_pages_never_overlap_and_never_pass_the_shown_rows_but_for_a_fold() {
        let pages = home();
        for rows in 1..=12 {
            let fit = fit_to_rows(&pages, rows);
            let bounds = GridBounds { columns: 12, rows };
            let mut taken: Vec<Occupancy> = (0..fit.cells.pages).map(|_| Occupancy::new(bounds)).collect();
            for (shown_page, shown) in fit.cells.placed.iter().flatten() {
                let cut = cut_to_rows(*shown, rows);
                assert!(taken[*shown_page].fits(cut), "{rows} rows: {shown:?} overlaps or passes the grid");
                taken[*shown_page].take(cut);
                if shown.row + shown.rows > rows {
                    assert!(shown.row == 0 || shown.rows > rows, "only a tall item folds, {rows} rows");
                }
            }
        }
    }

    #[test]
    fn a_panel_taller_than_the_rows_stays_home_cut_at_the_foot() {
        let fit = fit_to_rows(&home(), 6);
        assert_eq!(fit.cells.placed[2][0], (2, cell(0, 0, 6, 12)));
        assert!(!fit.visiting[2][0]);
        assert_eq!(cut_to_rows(cell(0, 0, 6, 12), 6), cell(0, 0, 6, 6));
    }

    #[test]
    fn a_visitor_straddling_the_last_shown_row_keeps_its_home_cells() {
        let mut text = String::from("[page.p1]\norder = 1\n");
        text.push_str(&tile("a", "p1", 1, 0, 0));
        text.push_str(&tile("b", "p1", 2, 0, 7));
        let start = store(&text);
        let eight = shown(&start, 8);
        assert_eq!(address(&eight, "tile.b").page, 1, "b, on rows 7 and 8, visits page 2");
        let onto = LayoutEdit::Place {
            item: address(&eight, "tile.a"),
            page: 0,
            cell: Some((0, 6)),
        };
        let refused = arrange_shown(start.start(), &[], &onto, 8, &mut Counter(0), &[], &|_| None);
        assert!(refused.is_err(), "row 7 is b's: nothing lands there");
        let beside = LayoutEdit::Place {
            item: address(&eight, "tile.a"),
            page: 0,
            cell: Some((2, 6)),
        };
        let moved = after(&start, &operations(&start, &beside, 8));
        let twelve = shown(&moved, 12);
        let b = address(&twelve, "tile.b");
        let cell = twelve.pages[b.page].cells[b.index];
        assert_eq!((b.page, cell.column, cell.row), (0, 0, 7), "b at home again, where it was");
        let pinned = LayoutEdit::Pin {
            target: TileTarget::App("Pinned!App".to_owned()),
            target_path: None,
            label: "Pinned".to_owned(),
            page: 0,
            cell: Some((0, 6)),
        };
        let pinned = shown(&after(&start, &operations(&start, &pinned, 8)), 12);
        let pin = address(&pinned, "tile.00000001");
        let pin_cell = pinned.pages[pin.page].cells[pin.index];
        assert!(pin_cell.row + pin_cell.rows <= 7 || pin_cell.column >= 2, "the pin keeps clear of b: {pin_cell:?}");
    }

    #[test]
    fn with_no_page_to_take_it_a_page_past_the_last_shows_a_visitor() {
        let pages = vec![vec![cell(0, 0, 12, 6), cell(0, 6, 12, 6)]];
        let fit = fit_to_rows(&pages, 6);
        assert_eq!(fit.cells.pages, 2);
        assert_eq!(fit.cells.placed[0][1], (1, cell(0, 0, 12, 6)));
        assert_eq!(fit.first_visited(), Some(1));
    }
}
