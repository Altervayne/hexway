//! Freeform pages kept safe: no tile is ever hidden, whether its page has no
//! room, a launcher comes back, or a cell is far past the grid; an edit
//! writes only the pages it touches; a keyboard step by a tile's own size
//! finds room on a full page; and the handover keeps every cell.
#[cfg(test)]
mod tests {
    use crate::config::config_file::LauncherEntry;
    use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
    use crate::config::handover::same_start;
    use crate::config::settings::{SettingsStore, StoreOperation};
    use crate::config::start::{
        ArrangeRefusal, IdSource, ItemAddress, LayoutEdit, PageAddress, StartItem, StartLayout,
        StartPage, StartProblem, TileSize, TileTarget, arrange, launcher_tile_operations, on_grid,
        resolve_start_layout,
    };

    struct Counter(u64);

    impl IdSource for Counter {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    fn store(text: &str, diagnostics: &mut Vec<Diagnostic>) -> SettingsStore {
        SettingsStore::from_bytes(Some(text.as_bytes()), diagnostics).expect("decodes")
    }

    fn tile(id: &str, page: &str, order: usize, size: &str, extra: &str) -> String {
        format!(
            "[tile.{id}]\nparent = page.{page}\norder = {order}\nsize = {size}\n\
             target = app:{id}!App\nlabel = {id}\n{extra}"
        )
    }

    fn cell(column: usize, row: usize) -> String {
        format!("col = {column}\nrow = {row}\n")
    }

    fn term() -> Vec<LauncherEntry> {
        vec![LauncherEntry {
            section_name: "launcher.Term".to_owned(),
            label: "Term".to_owned(),
            target: "x.exe".to_owned(),
        }]
    }

    fn address(layout: &StartLayout, page: usize, index: usize) -> ItemAddress {
        ItemAddress {
            page,
            index,
            tab: None,
            folder_index: None,
            record: layout.pages[page].items[index].record().map(str::to_owned),
        }
    }

    /// Where `record` shows: its page and cell.
    fn find(layout: &StartLayout, record: &str) -> Option<(usize, (u32, u32))> {
        layout.pages.iter().enumerate().find_map(|(number, page)| {
            let index = page
                .items
                .iter()
                .position(|item| item.record() == Some(record))?;
            let cell = page.cells[index];
            Some((number, (cell.column, cell.row)))
        })
    }

    /// The records a read moved or found no room for.
    fn reported(diagnostics: &[Diagnostic]) -> Vec<String> {
        diagnostics
            .iter()
            .filter_map(|diagnostic| match &diagnostic.kind {
                DiagnosticKind::StartRecord {
                    record,
                    problem: StartProblem::CellMoved { .. } | StartProblem::NoRoom { .. },
                } => Some(record.clone()),
                _ => None,
            })
            .collect()
    }

    /// Every item sits on the grid and overlaps no other on its page.
    fn assert_on_grid_apart(layout: &StartLayout) {
        for page in &layout.pages {
            for (first, one) in page.cells.iter().enumerate() {
                assert!(on_grid(*one), "{one:?}");
                for other in &page.cells[first + 1..] {
                    let apart = one.column + one.columns <= other.column
                        || other.column + other.columns <= one.column
                        || one.row + one.rows <= other.row
                        || other.row + other.rows <= one.row;
                    assert!(apart, "{one:?} {other:?}");
                }
            }
        }
    }

    /// `edit` applied to `text` and read back: the layout and what the read
    /// reported.
    fn edited(text: &str, launchers: &[LauncherEntry], edit: &LayoutEdit) -> (StartLayout, Vec<String>) {
        let start = store(text, &mut Vec::new());
        let arrangement =
            arrange(start.start(), launchers, edit, &mut Counter(0), &[], &|_| None)
                .expect("the edit applies");
        let (after, _) = start
            .with_operations(&arrangement.operations)
            .expect("applies");
        let mut diagnostics = Vec::new();
        let reread = store(&after.line_texts().join("\n"), &mut diagnostics);
        (resolve_start_layout(reread.start(), launchers), reported(&diagnostics))
    }

    /// Nine large tiles fill a freeform page.
    fn full_large_page() -> String {
        let mut text = String::from("[page.p1]\norder = 1\n");
        for index in 0..9 {
            let at = cell((index % 3) * 4, (index / 3) * 4);
            text.push_str(&tile(&format!("t{index}"), "p1", index + 2, "large", &at));
        }
        text
    }

    /// Thirty-six mediums fill a flowing page, and a second page holds one.
    fn full_medium_page() -> String {
        let mut text = String::from("[page.p1]\norder = 1\n[page.p2]\norder = 2\n");
        for index in 0..36 {
            text.push_str(&tile(&format!("t{index}"), "p1", index + 1, "medium", ""));
        }
        text.push_str(&tile("other", "p2", 1, "medium", ""));
        text
    }

    // ###################
    // # No tile hidden #
    // ###################

    #[test]
    fn a_launcher_with_no_room_on_a_full_page_shows_on_a_page_after_it() {
        let start = store(&full_large_page(), &mut Vec::new());
        let layout = resolve_start_layout(start.start(), &term());
        assert_on_grid_apart(&layout);
        assert_eq!(layout.pages.len(), 2, "a page after it holds the launcher");
        assert_eq!(layout.pages[1].items.len(), 1);
        assert_eq!(layout.notice.spilled, 1);
        assert_eq!(layout.notice.landed_on, Some(1));
    }

    #[test]
    fn a_tile_listed_first_with_no_room_shows_on_a_page_after_it_and_is_reported() {
        let text = full_large_page() + &tile("first", "p1", 1, "medium", "");
        let mut diagnostics = Vec::new();
        let start = store(&text, &mut diagnostics);
        let layout = resolve_start_layout(start.start(), &[]);
        assert_on_grid_apart(&layout);
        assert_eq!(find(&layout, "tile.first"), Some((1, (0, 0))));
        assert_eq!(find(&layout, "tile.t0"), Some((0, (0, 0))), "the placed keep theirs");
        let no_room = diagnostics.iter().any(|diagnostic| {
            matches!(
                &diagnostic.kind,
                DiagnosticKind::StartRecord {
                    record,
                    problem: StartProblem::NoRoom { page: 2 },
                } if record == "tile.first"
            )
        });
        assert!(no_room, "{diagnostics:?}");
    }

    #[test]
    fn a_returning_launcher_takes_a_free_place_and_never_the_tile_now_on_its_cell() {
        let mut text = String::from("[page.p1]\norder = 1\n[page.p2]\norder = 2\n");
        text.push_str(
            "[tile.l]\nparent = page.p1\norder = 1\nsize = medium\n\
             target = config:launcher.term\ncol = 0\nrow = 0\n",
        );
        let mut order = 2;
        for row in 0..4 {
            for column in 0..6 {
                if (row, column) != (0, 0) {
                    let at = cell(column * 2, row * 2);
                    text.push_str(&tile(&format!("t{row}{column}"), "p1", order, "medium", &at));
                    order += 1;
                }
            }
        }
        text.push_str(&tile("spare", "p2", 1, "medium", ""));
        let start = store(&text, &mut Vec::new());
        let without = resolve_start_layout(start.start(), &[]);
        let edit = LayoutEdit::Place {
            item: address(&without, 1, 0),
            page: 0,
            cell: Some((0, 0)),
        };
        let (layout, _) = edited(&text, &[], &edit);
        assert_eq!(find(&layout, "tile.spare"), Some((0, (0, 0))));
        let mut diagnostics = Vec::new();
        let start = store(&text, &mut Vec::new());
        let arrangement = arrange(start.start(), &[], &edit, &mut Counter(0), &[], &|_| None)
            .expect("placed");
        let (after, _) = start
            .with_operations(&arrangement.operations)
            .expect("applies");
        let back = store(&after.line_texts().join("\n"), &mut diagnostics);
        let layout = resolve_start_layout(back.start(), &term());
        assert_on_grid_apart(&layout);
        assert_eq!(find(&layout, "tile.spare"), Some((0, (0, 0))), "the person's tile stays");
        let launcher = find(&layout, "tile.l").expect("the launcher shows");
        assert_ne!(launcher, (0, (0, 0)));
    }

    #[test]
    fn a_cell_far_past_the_grid_never_panics_and_shows_on_the_grid_reported() {
        let huge = u32::MAX.to_string();
        for (column, row) in [(huge.as_str(), "0"), ("0", huge.as_str()), ("4294967290", "3")] {
            let text = format!(
                "[page.p1]\norder = 1\n{}{}",
                tile("a", "p1", 1, "medium", &format!("col = {column}\nrow = {row}\n")),
                tile("b", "p1", 2, "medium", &cell(0, 0)),
            );
            let mut diagnostics = Vec::new();
            let start = store(&text, &mut diagnostics);
            let layout = resolve_start_layout(start.start(), &[]);
            assert_on_grid_apart(&layout);
            assert_eq!(find(&layout, "tile.b"), Some((0, (0, 0))), "{column} {row}");
            assert_eq!(reported(&diagnostics), ["tile.a"], "{column} {row}");
        }
    }

    // ###############################
    // # An edit writes what it moves #
    // ###############################

    #[test]
    fn an_edit_on_page_two_leaves_a_flowing_page_one_and_its_launcher_alone() {
        let sizes = [
            "large", "small", "small", "small", "small", "small", "wide", "medium", "small",
            "medium",
        ];
        let mut text = String::from("[page.p1]\norder = 1\n[page.p2]\norder = 2\n");
        for (index, size) in sizes.iter().enumerate() {
            text.push_str(&tile(&format!("t{index}"), "p1", index + 1, size, ""));
        }
        text.push_str(&tile("x", "p2", 1, "medium", ""));
        text.push_str(&tile("y", "p2", 2, "medium", ""));
        let start = store(&text, &mut Vec::new());
        let before = resolve_start_layout(start.start(), &term());
        let edit = LayoutEdit::Place {
            item: address(&before, 1, 0),
            page: 1,
            cell: Some((6, 4)),
        };
        let arrangement = arrange(start.start(), &term(), &edit, &mut Counter(0), &[], &|_| None)
            .expect("placed");
        let page_one_written = arrangement.operations.iter().any(|operation| {
            matches!(operation, StoreOperation::SetKey { section, .. }
                if section.starts_with("tile.t"))
                || matches!(operation, StoreOperation::InsertRecord { lines, .. }
                    if lines.iter().any(|line| line.starts_with("col")))
        });
        assert!(!page_one_written, "{:#?}", arrangement.operations);
        let (after, _) = start
            .with_operations(&arrangement.operations)
            .expect("applies");
        let shown = resolve_start_layout(after.start(), &term());
        assert_eq!(before.pages[0].cells, shown.pages[0].cells, "page 1 untouched");
    }

    #[test]
    fn the_handover_keeps_every_cell_and_counts_as_the_same_start() {
        let sizes = [
            "large", "small", "small", "small", "small", "small", "wide", "medium", "small",
            "medium",
        ];
        let mut text = String::from("[page.p1]\norder = 1\n");
        for (index, size) in sizes.iter().enumerate() {
            text.push_str(&tile(&format!("t{index}"), "p1", index + 1, size, ""));
        }
        let start = store(&text, &mut Vec::new());
        let before = resolve_start_layout(start.start(), &term());
        let (operations, _) =
            launcher_tile_operations(start.start(), &term(), &mut Counter(0), &[]);
        let (after, _) = start.with_operations(&operations).expect("applies");
        let shown = resolve_start_layout(after.start(), &[]);
        assert_eq!(before.pages[0].cells, shown.pages[0].cells);
        assert!(same_start(&before, &term(), &shown));
    }

    #[test]
    fn the_read_reports_exactly_what_the_layout_moves() {
        let mut text = full_large_page();
        text.push_str(&tile("first", "p1", 1, "medium", ""));
        text.push_str(
            "[page.p2]\norder = 2\n[tile.l]\nparent = page.p2\norder = 1\nsize = medium\n\
             target = config:launcher.term\ncol = 0\nrow = 0\n",
        );
        text.push_str(&tile("a", "p2", 2, "medium", &cell(0, 0)));
        text.push_str(&tile("b", "p2", 3, "medium", "col = 30\nrow = 1\n"));
        let mut diagnostics = Vec::new();
        let start = store(&text, &mut diagnostics);
        let layout = resolve_start_layout(start.start(), &term());
        let notice = layout.notice;
        assert_eq!((notice.moved, notice.spilled), (2, 1));
        assert_eq!(reported(&diagnostics), ["tile.l", "tile.b", "tile.first"]);
    }

    #[test]
    fn a_tile_on_another_cell_is_not_the_same_start() {
        let text = |column: usize| {
            format!(
                "[page.p1]\norder = 1\n{}{}",
                tile("a", "p1", 1, "medium", &cell(0, 0)),
                tile("b", "p1", 2, "medium", &cell(column, 4)),
            )
        };
        let layout = |text: &str| resolve_start_layout(store(text, &mut Vec::new()).start(), &[]);
        assert!(same_start(&layout(&text(6)), &[], &layout(&text(6))));
        assert!(!same_start(&layout(&text(6)), &[], &layout(&text(8))));
    }

    #[test]
    fn a_launcher_handed_over_on_an_untouched_page_comes_after_its_hand_set_orders() {
        let mut text = String::from("[page.p1]\norder = 1\n");
        for (index, order) in [3, 10, 40].iter().enumerate() {
            text.push_str(&tile(&format!("t{index}"), "p1", *order, "medium", ""));
        }
        let start = store(&text, &mut Vec::new());
        let before = resolve_start_layout(start.start(), &term());
        let (operations, _) =
            launcher_tile_operations(start.start(), &term(), &mut Counter(0), &[]);
        let rewritten = operations.iter().any(|operation| {
            matches!(operation, StoreOperation::SetKey { section, .. } if section.starts_with("tile.t"))
        });
        assert!(!rewritten, "{operations:#?}");
        let inserted = operations.iter().find_map(|operation| match operation {
            StoreOperation::InsertRecord { lines, .. } => Some(lines.clone()),
            _ => None,
        });
        let inserted = inserted.expect("the launcher's tile is written");
        assert!(inserted.contains(&"order = 41".to_owned()), "{inserted:?}");
        assert!(!inserted.iter().any(|line| line.starts_with("col")), "{inserted:?}");
        let (after, _) = start.with_operations(&operations).expect("applies");
        let shown = resolve_start_layout(after.start(), &[]);
        assert_eq!(before.pages[0].cells, shown.pages[0].cells);
    }

    #[test]
    fn a_spill_onto_a_flowing_page_holds_still_through_an_edit_elsewhere() {
        let mut text = full_large_page();
        text.push_str(&tile("extra", "p1", 11, "medium", ""));
        text.push_str("[page.p2]\norder = 2\n[page.p3]\norder = 3\n");
        let sizes = [
            "large", "small", "small", "small", "small", "small", "wide", "medium", "small",
            "medium",
        ];
        for (index, size) in sizes.iter().enumerate() {
            text.push_str(&tile(&format!("f{index}"), "p2", index + 1, size, ""));
        }
        text.push_str(&tile("x", "p3", 1, "medium", ""));
        let start = store(&text, &mut Vec::new());
        let before = resolve_start_layout(start.start(), &[]);
        assert_eq!(find(&before, "tile.extra").map(|(page, _)| page), Some(1));
        let edit = LayoutEdit::Place {
            item: address(&before, 2, 0),
            page: 2,
            cell: Some((6, 4)),
        };
        let (shown, reports) = edited(&text, &[], &edit);
        assert!(reports.is_empty(), "{reports:?}");
        let records = |layout: &StartLayout| -> Vec<(Option<String>, (u32, u32))> {
            let page = &layout.pages[1];
            let cells = page.cells.iter().map(|cell| (cell.column, cell.row));
            page.items.iter().map(|item| item.record().map(str::to_owned)).zip(cells).collect()
        };
        assert_eq!(records(&before), records(&shown), "page 2 holds still");
    }

    #[test]
    fn a_tile_moved_on_a_freeform_page_leaves_every_other_tile_where_it_was() {
        let mut text = String::from("[page.p1]\norder = 1\n");
        let places = [(0, 0), (5, 1), (9, 0), (2, 5), (8, 6)];
        for (index, (column, row)) in places.iter().enumerate() {
            let at = cell(*column, *row);
            text.push_str(&tile(&format!("t{index}"), "p1", index + 1, "medium", &at));
        }
        let start = store(&text, &mut Vec::new());
        let before = resolve_start_layout(start.start(), &[]);
        let edit = LayoutEdit::Place {
            item: address(&before, 0, 0),
            page: 0,
            cell: Some((0, 3)),
        };
        let (layout, reports) = edited(&text, &[], &edit);
        assert!(reports.is_empty(), "{reports:?}");
        assert_eq!(find(&layout, "tile.t0"), Some((0, (0, 3))));
        for (index, (column, row)) in places.iter().enumerate().skip(1) {
            let record = format!("tile.t{index}");
            assert_eq!(find(&layout, &record), Some((0, (*column as u32, *row as u32))));
        }
    }

    #[test]
    fn a_tile_pinned_to_a_freeform_page_is_written_where_it_shows() {
        let text = format!(
            "[page.p1]\norder = 1\n{}{}",
            tile("a", "p1", 1, "medium", &cell(0, 0)),
            tile("b", "p1", 2, "medium", &cell(6, 2)),
        );
        let start = store(&text, &mut Vec::new());
        let edit = LayoutEdit::Pin {
            target: TileTarget::App("Pinned!App".to_owned()),
            target_path: None,
            label: "Pinned".to_owned(),
            page: 0,
            cell: None,
        };
        let arrangement = arrange(start.start(), &[], &edit, &mut Counter(0), &[], &|_| None)
            .expect("pinned");
        let inserted = arrangement.operations.iter().find_map(|operation| match operation {
            StoreOperation::InsertRecord { lines, .. } => Some(lines.join("\n")),
            _ => None,
        });
        let inserted = inserted.expect("a new tile");
        assert!(inserted.contains("col = ") && inserted.contains("row = "), "{inserted}");
        let (layout, reports) = edited(&text, &[], &edit);
        assert!(reports.is_empty(), "{reports:?}");
        assert_on_grid_apart(&layout);
    }

    #[test]
    fn a_tile_pinned_to_a_full_page_lands_on_the_next_page_with_room() {
        let edit = LayoutEdit::Pin {
            target: TileTarget::App("Pinned!App".to_owned()),
            target_path: None,
            label: "Pinned".to_owned(),
            page: 0,
            cell: None,
        };
        let (layout, reports) = edited(&full_medium_page(), &[], &edit);
        assert!(reports.is_empty(), "{reports:?}");
        assert_on_grid_apart(&layout);
        assert_eq!(layout.pages[0].items.len(), 36, "the full page takes nothing");
        assert_eq!(layout.pages[1].items.len(), 2, "the next page takes it");
    }

    #[test]
    fn a_tile_sent_to_a_full_pages_first_free_cell_is_refused() {
        let start = store(&full_medium_page(), &mut Vec::new());
        let layout = resolve_start_layout(start.start(), &[]);
        let other = ItemAddress {
            page: 1,
            index: 0,
            tab: None,
            folder_index: None,
            record: layout.pages[1].items[0].record().map(str::to_owned),
        };
        let sent = LayoutEdit::Place { item: other, page: 0, cell: None };
        let refused = arrange(start.start(), &[], &sent, &mut Counter(0), &[], &|_| None);
        assert_eq!(refused.map(|_| ()), Err(ArrangeRefusal::NoRoom), "a page with no room refuses");
    }

    #[test]
    fn a_deleted_pages_launcher_tile_settles_past_a_full_first_page() {
        let mut text = full_medium_page();
        text.push_str(
            "[tile.l]\nparent = page.p2\norder = 2\nsize = medium\n\
             target = config:launcher.term\ncol = 4\nrow = 4\n[page.p3]\norder = 3\n",
        );
        text.push_str(&tile("last", "p3", 1, "medium", ""));
        let start = store(&text, &mut Vec::new());
        let before = resolve_start_layout(start.start(), &term());
        let edit = LayoutEdit::DeletePage {
            page: PageAddress {
                index: 1,
                record: before.pages[1].record.clone(),
            },
        };
        let (layout, reports) = edited(&text, &term(), &edit);
        assert!(reports.is_empty(), "{reports:?}");
        assert_on_grid_apart(&layout);
        assert_eq!(layout.pages.len(), 2, "no page is made for it");
        assert!(find(&layout, "tile.l").is_some_and(|(page, _)| page == 1));
    }

    #[test]
    fn deleting_the_page_that_holds_a_launcher_with_no_room_is_refused() {
        let start = store(&full_large_page(), &mut Vec::new());
        let layout = resolve_start_layout(start.start(), &term());
        assert_eq!(layout.pages.len(), 2, "the launcher shows on a page of its own");
        let edit = LayoutEdit::DeletePage {
            page: PageAddress {
                index: 1,
                record: None,
            },
        };
        assert_eq!(
            arrange(start.start(), &term(), &edit, &mut Counter(0), &[], &|_| None),
            Err(ArrangeRefusal::LauncherNoRoom)
        );
    }

    #[test]
    fn a_group_made_on_a_small_tile_takes_its_one_cell_and_picks_make_a_medium_one_that_pushes() {
        let text = format!(
            "[page.p1]\norder = 1\n{}{}{}",
            tile("a", "p1", 1, "small", &cell(0, 0)),
            tile("b", "p1", 2, "small", &cell(1, 0)),
            tile("c", "p1", 3, "small", &cell(6, 6)),
        );
        let start = store(&text, &mut Vec::new());
        let before = resolve_start_layout(start.start(), &[]);
        let edit = LayoutEdit::MakeFolder {
            target: address(&before, 0, 0),
            dragged: address(&before, 0, 2),
        };
        let (layout, reports) = edited(&text, &[], &edit);
        assert!(reports.is_empty(), "{reports:?}");
        assert_on_grid_apart(&layout);
        let group_cell = |layout: &crate::config::start::StartLayout| {
            let group = layout.pages[0]
                .items
                .iter()
                .position(|item| matches!(item, StartItem::Folder { .. }))
                .expect("a group");
            let cell = layout.pages[0].cells[group];
            (cell.column, cell.row, cell.columns, cell.rows)
        };
        assert_eq!(group_cell(&layout), (0, 0, 1, 1), "the target's own footprint");
        assert_eq!(find(&layout, "tile.b"), Some((0, (1, 0))), "nothing pushed");
        let picks = LayoutEdit::FolderFromSelection {
            items: vec![address(&before, 0, 0), address(&before, 0, 2)],
        };
        let (layout, reports) = edited(&text, &[], &picks);
        assert!(reports.is_empty(), "{reports:?}");
        assert_on_grid_apart(&layout);
        assert_eq!(group_cell(&layout), (0, 0, 2, 2), "picks make a medium group");
        assert_ne!(find(&layout, "tile.b"), Some((0, (1, 0))), "pushed aside");
    }

    #[test]
    fn a_step_by_a_tiles_own_size_on_a_full_page_always_finds_room() {
        let text = full_medium_page();
        let start = store(&text, &mut Vec::new());
        let layout = resolve_start_layout(start.start(), &[]);
        for index in 0..36 {
            let held = layout.pages[0].cells[index];
            for (across, down) in [(2i64, 0i64), (-2, 0), (0, 2), (0, -2)] {
                let column = i64::from(held.column) + across;
                let row = i64::from(held.row) + down;
                if !(0..=10).contains(&column) || !(0..=10).contains(&row) {
                    continue;
                }
                let edit = LayoutEdit::Place {
                    item: address(&layout, 0, index),
                    page: 0,
                    cell: Some((column as u32, row as u32)),
                };
                let placed = arrange(start.start(), &[], &edit, &mut Counter(0), &[], &|_| None);
                assert!(placed.is_ok(), "t{index} to {column},{row}");
            }
        }
    }

    /// Random places, resizes, folders and pins, with a launcher: a page the
    /// edit did not touch keeps every cell, and the file reads back settled.
    #[test]
    fn any_edit_leaves_the_cells_of_the_pages_it_does_not_touch() {
        let mut seed = 0x51ED_2701_u32;
        let mut next = |bound: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % bound.max(1)
        };
        let sizes = ["small", "medium", "wide", "large"];
        for round in 0..150 {
            let mut text = String::from("[page.p1]\norder = 1\n[page.p2]\norder = 2\n[page.p3]\norder = 3\n");
            let mut orders = [0usize; 3];
            for index in 0..6 + next(14) {
                let which = next(3);
                orders[which] += 1;
                let page = ["p1", "p2", "p3"][which];
                let at = if next(3) == 0 { cell(next(11), next(7)) } else { String::new() };
                text.push_str(&tile(&format!("t{index}"), page, orders[which], sizes[next(4)], &at));
            }
            let mut first_reports = Vec::new();
            let start = store(&text, &mut first_reports);
            let first_reports = reported(&first_reports);
            let before = resolve_start_layout(start.start(), &term());
            let page = next(before.pages.len());
            if before.pages[page].items.is_empty() {
                continue;
            }
            let item = address(&before, page, next(before.pages[page].items.len()));
            let other_page = next(before.pages.len());
            let (edit, touched) = match next(4) {
                0 => (
                    LayoutEdit::Place {
                        item,
                        page: other_page,
                        cell: Some((next(12) as u32, next(8) as u32)),
                    },
                    vec![page, other_page],
                ),
                1 => (
                    LayoutEdit::Resize {
                        item,
                        size: [TileSize::Small, TileSize::Medium, TileSize::Wide, TileSize::Large]
                            [next(4)]
                            .footprint(),
                    },
                    vec![page],
                ),
                2 if !before.pages[other_page].items.is_empty() => (
                    LayoutEdit::MakeFolder {
                        target: address(&before, other_page, next(before.pages[other_page].items.len())),
                        dragged: item,
                    },
                    vec![page, other_page],
                ),
                _ => (
                    LayoutEdit::Pin {
                        target: TileTarget::App(format!("P{round}!App")),
                        target_path: None,
                        label: "P".to_owned(),
                        page: other_page,
                        cell: None,
                    },
                    vec![other_page],
                ),
            };
            let Ok(arrangement) =
                arrange(start.start(), &term(), &edit, &mut Counter(0), &[], &|_| None)
            else {
                continue;
            };
            let (after, _) = start
                .with_operations(&arrangement.operations)
                .expect("applies");
            let mut diagnostics = Vec::new();
            let reread = store(&after.line_texts().join("\n"), &mut diagnostics);
            let shown = resolve_start_layout(reread.start(), &term());
            assert_on_grid_apart(&shown);
            let reports = reported(&diagnostics);
            let new_reports = reports.iter().filter(|record| !first_reports.contains(record));
            assert_eq!(new_reports.count(), 0, "round {round} {edit:?} {reports:?}");
            let records = |page: &StartPage| -> Vec<Option<String>> {
                page.items.iter().map(|item| item.record().map(str::to_owned)).collect()
            };
            for (number, was) in before.pages.iter().enumerate() {
                let now = shown.pages.iter().find(|now| now.record == was.record);
                let Some(now) = now.filter(|_| !touched.contains(&number)) else {
                    continue;
                };
                if was.record.is_some() && records(was) == records(now) {
                    assert_eq!(was.cells, now.cells, "round {round} page {number} {edit:?}");
                }
            }
        }
    }
}
