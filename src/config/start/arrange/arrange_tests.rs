//! The layout edits against real `settings.ini` text: each edit is built,
//! committed to a store, and the layout read back. The stored invariants hold
//! after every step (one parent each, orders 1..n on every parent the step
//! touched, structural keys written at creation), what has no record is
//! written exactly as shown on the first edit, and no sequence of edits but an
//! unpin ever loses or duplicates a tile.
#[cfg(test)]
mod tests {

    use crate::config::config_file::LauncherEntry;
    use crate::config::settings::{SettingsStore, StoreOperation};
    use crate::config::start::{
        ArrangeRefusal, EditSaid, IdSource, ItemAddress, ItemName, LayoutEdit, PageAddress, arrange,
    };
    use crate::config::start::{
        StartItem, StartLayout, StartTile, TileSize, TileTarget, resolve_start_layout,
        test_folder_name,
    };

    /// Ids counting up from one.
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

    fn launcher(section: &str, label: &str) -> LauncherEntry {
        LauncherEntry {
            section_name: section.to_owned(),
            label: label.to_owned(),
            target: "x.exe".to_owned(),
        }
    }

    /// Build `edit` against `current` and commit it, returning the new store and
    /// the operations.
    fn edited(
        current: &SettingsStore,
        launchers: &[LauncherEntry],
        edit: &LayoutEdit,
        ids: &mut Counter,
    ) -> Result<(SettingsStore, Vec<StoreOperation>), ArrangeRefusal> {
        let arrangement = arrange(current.start(), launchers, edit, ids, &[], &|_| None)?;
        let (next, _) = current
            .with_operations(&arrangement.operations)
            .expect("the step applies");
        Ok((next, arrangement.operations))
    }

    fn layout(current: &SettingsStore, launchers: &[LauncherEntry]) -> StartLayout {
        resolve_start_layout(current.start(), launchers)
    }

    fn labels(layout: &StartLayout, page: usize) -> Vec<String> {
        layout.pages[page]
            .items
            .iter()
            .map(|item| match item {
                StartItem::Tile(tile) => tile.test_name(),
                StartItem::Folder { name, tiles, .. } => {
                    let inner: Vec<String> = tiles.iter().map(StartTile::test_name).collect();
                    format!("{}[{}]", test_folder_name(name), inner.join(","))
                }
                StartItem::Label(label) => format!("label {}", label.text),
                StartItem::Panel(panel) => format!("panel {}", panel.record),
            })
            .collect()
    }

    /// The address of the item labelled `label` on `page`.
    fn address(layout: &StartLayout, page: usize, label: &str) -> ItemAddress {
        for (index, item) in layout.pages[page].items.iter().enumerate() {
            match item {
                StartItem::Tile(tile) if tile.test_name() == label => {
                    return ItemAddress {
                        page,
                        index,
                        tab: None,
                        folder_index: None,
                        record: tile.record.clone(),
                    };
                }
                StartItem::Folder {
                    tiles,
                    name,
                    record,
                    ..
                } => {
                    if test_folder_name(name) == label {
                        return ItemAddress {
                            page,
                            index,
                            tab: None,
                            folder_index: None,
                            record: Some(record.clone()),
                        };
                    }
                    if let Some(inner) = tiles.iter().position(|tile| tile.test_name() == label) {
                        return ItemAddress {
                            page,
                            index,
                            tab: None,
                            folder_index: Some(inner),
                            record: tiles[inner].record.clone(),
                        };
                    }
                }
                StartItem::Label(written) if format!("label {}", written.text) == label => {
                    return ItemAddress {
                        page,
                        index,
                        tab: None,
                        folder_index: None,
                        record: Some(written.record.clone()),
                    };
                }
                StartItem::Tile(_) | StartItem::Label(_) | StartItem::Panel(_) => {}
            }
        }
        panic!("{label} is not on page {page}");
    }

    /// Every key of every record, to check the stored invariants.
    fn records(current: &SettingsStore) -> Vec<(String, Vec<(String, String)>)> {
        let mut found: Vec<(String, Vec<(String, String)>)> = Vec::new();
        for line in current.line_texts() {
            let line = line.trim().to_owned();
            if let Some(name) = line
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
            {
                found.push((name.to_owned(), Vec::new()));
            } else if let (Some((key, value)), Some(last)) =
                (line.split_once('='), found.last_mut())
            {
                last.1
                    .push((key.trim().to_owned(), value.trim().to_owned()));
            }
        }
        found
    }

    /// Every layout record has its structural keys, and orders are 1..n under
    /// every parent.
    fn assert_stored_invariants(current: &SettingsStore) {
        let all = records(current);
        let value = |entries: &[(String, String)], key: &str| {
            entries
                .iter()
                .find(|(found, _)| found == key)
                .map(|(_, value)| value.clone())
        };
        let mut parents: Vec<(String, Vec<u32>)> = Vec::new();
        for (name, entries) in &all {
            let class = name.split('.').next().unwrap_or_default();
            let required: &[&str] = match class {
                "page" => &["order"],
                "folder" => &["parent", "order", "size"],
                "tile" => &["parent", "order", "size", "target"],
                _ => continue,
            };
            for key in required {
                assert!(
                    value(entries, key).is_some(),
                    "{name} has no {key}: {all:?}"
                );
            }
            let parent = value(entries, "parent").unwrap_or_else(|| "pages".to_owned());
            let order: u32 = value(entries, "order").unwrap().parse().unwrap();
            match parents.iter_mut().find(|(found, _)| *found == parent) {
                Some((_, orders)) => orders.push(order),
                None => parents.push((parent, vec![order])),
            }
        }
        for (parent, mut orders) in parents {
            orders.sort_unstable();
            let expected: Vec<u32> = (1..=orders.len() as u32).collect();
            assert_eq!(orders, expected, "orders under {parent}");
        }
    }

    /// Every tile's target, sorted: the multiset no edit but an unpin changes.
    fn targets(layout: &StartLayout) -> Vec<String> {
        let mut found: Vec<String> = layout.tiles().map(|tile| format!("{:?}", tile.target)).collect();
        found.sort();
        found
    }

    const FOUR_TILES: &str = "[page.p1]\norder = 1\nname = Work\n\
    [tile.mail]\nparent = page.p1\norder = 1\nsize = medium\ntarget = app:Mail!App\nlabel = Mail\n\
    [tile.notes]\nparent = page.p1\norder = 2\nsize = medium\ntarget = app:Notes!App\nlabel = Notes\n\
    [tile.music]\nparent = page.p1\norder = 3\nsize = medium\ntarget = app:Music!App\nlabel = Music\n\
    [tile.files]\nparent = page.p1\norder = 4\nsize = medium\ntarget = path:C:\\Files\nlabel = Files\n";

    #[test]
    fn the_first_edit_writes_the_seed_and_the_launchers_exactly_as_shown() {
        let launchers = [launcher("launcher.Term", "Term")];
        let start = store("[look]\nform = docked\n");
        let before = layout(&start, &launchers);
        assert_eq!(
            labels(&before, 0),
            ["Files", "Settings", "Hexway settings", "Term"]
        );
        let edit = LayoutEdit::Place {
            item: address(&before, 0, "Files"),
            page: 0,
            cell: Some((8, 0)),
        };
        let (after, operations) = edited(&start, &launchers, &edit, &mut Counter(0)).unwrap();
        assert!(
            operations
                .iter()
                .all(|operation| matches!(operation, StoreOperation::InsertRecord { .. }))
        );
        assert_eq!(operations.len(), 5, "one page and four tiles");
        let shown = layout(&after, &launchers);
        // Stored, the seed's app tiles name their apps as any pinned app does:
        // Start shows the installed app's own name in place of these.
        assert_eq!(
            labels(&shown, 0),
            ["immersivecontrolpanel", "Hexway settings", "Term", "Explorer"]
        );
        let StartItem::Tile(files) = &shown.pages[0].items[3] else {
            panic!("a tile");
        };
        assert!(files.label_from_app && files.default_name.is_none());
        assert!(shown.pages[0].record.is_some());
        let all_recorded = shown.pages[0]
            .items
            .iter()
            .all(|item| item.record().is_some());
        assert!(
            all_recorded,
            "nothing shown is without a record after an edit"
        );
        assert_stored_invariants(&after);
        assert!(
            after.line_texts().contains(&"[look]".to_owned()),
            "the rest of the file stays"
        );
    }

    #[test]
    fn a_folder_made_of_two_tiles_takes_the_target_place_and_renumbers_the_source() {
        let start = store(FOUR_TILES);
        let before = layout(&start, &[]);
        let edit = LayoutEdit::MakeFolder {
            target: address(&before, 0, "Notes"),
            dragged: address(&before, 0, "Files"),
        };
        let arrangement =
            arrange(start.start(), &[], &edit, &mut Counter(0), &[], &|_| None).unwrap();
        assert_eq!(
            arrangement.announcement,
            [EditSaid::MadeFolderOf {
                target: ItemName::Own("Notes".to_owned()),
                dragged: ItemName::Own("Files".to_owned()),
            }]
        );
        assert_eq!(
            arrangement
                .to_name
                .as_ref()
                .map(|folder| (folder.page, folder.index)),
            Some((0, 1))
        );
        let (after, _) = start.with_operations(&arrangement.operations).unwrap();
        assert_eq!(
            labels(&layout(&after, &[]), 0),
            ["Mail", "Group[Notes,Files]", "Music"]
        );
        assert_stored_invariants(&after);
        assert_eq!(targets(&layout(&after, &[])), targets(&before));
    }

    #[test]
    fn a_folder_left_with_one_tile_or_none_stays_and_dropping_back_changes_nothing() {
        let start = store(FOUR_TILES);
        let mut ids = Counter(0);
        let before = layout(&start, &[]);
        let make = LayoutEdit::MakeFolder {
            target: address(&before, 0, "Notes"),
            dragged: address(&before, 0, "Mail"),
        };
        let (with_folder, _) = edited(&start, &[], &make, &mut ids).unwrap();
        let shown = layout(&with_folder, &[]);
        assert_eq!(labels(&shown, 0), ["Group[Notes,Mail]", "Music", "Files"]);

        // Dropping a folder's own tile back on it, at its own place, is nothing.
        let same = LayoutEdit::MoveIntoFolder {
            item: address(&shown, 0, "Mail"),
            folder: address(&shown, 0, "Group"),
            index: Some(1),
        };
        assert_eq!(
            arrange(with_folder.start(), &[], &same, &mut ids, &[], &|_| None),
            Err(ArrangeRefusal::NothingChanged)
        );

        let out = LayoutEdit::Place {
            item: address(&shown, 0, "Mail"),
            page: 0,
            cell: Some((8, 0)),
        };
        let arrangement =
            arrange(with_folder.start(), &[], &out, &mut ids, &[], &|_| None).unwrap();
        assert_eq!(arrangement.announcement, [], "nothing came apart");
        let (one_left, _) = with_folder
            .with_operations(&arrangement.operations)
            .unwrap();
        assert_eq!(
            labels(&layout(&one_left, &[]), 0),
            ["Group[Notes]", "Music", "Files", "Mail"]
        );
        let shown = layout(&one_left, &[]);
        let last_out = LayoutEdit::Place {
            item: address(&shown, 0, "Notes"),
            page: 0,
            cell: Some((0, 4)),
        };
        let (emptied, _) = edited(&one_left, &[], &last_out, &mut ids).unwrap();
        assert_eq!(
            labels(&layout(&emptied, &[]), 0),
            ["Group[]", "Music", "Files", "Mail", "Notes"],
            "an emptied group keeps its place"
        );
        assert!(emptied.line_texts().iter().any(|line| line.starts_with("[folder.")));
        assert_stored_invariants(&emptied);
    }

    #[test]
    fn a_stale_address_is_refused() {
        let start = store(FOUR_TILES);
        let before = layout(&start, &[]);
        let mut wrong = address(&before, 0, "Mail");
        wrong.record = Some("tile.notes".to_owned());
        let edit = LayoutEdit::Remove { item: wrong };
        assert_eq!(
            arrange(start.start(), &[], &edit, &mut Counter(0), &[], &|_| None),
            Err(ArrangeRefusal::Stale)
        );
    }

    fn mediums(count: usize) -> String {
        let mut text = String::from("[page.p1]\norder = 1\n");
        for index in 1..=count {
            text.push_str(&format!(
            "[tile.t{index}]\nparent = page.p1\norder = {index}\nsize = medium\ntarget = app:A{index}!App\nlabel = T{index}\n"
        ));
        }
        text
    }

    #[test]
    fn a_resize_pushes_the_tiles_it_grows_over_or_is_refused_with_no_room() {
        let full = store(&mediums(24));
        let edit = LayoutEdit::Resize {
            item: address(&layout(&full, &[]), 0, "T1"),
            size: TileSize::Large.footprint(),
        };
        assert_eq!(
            arrange(full.start(), &[], &edit, &mut Counter(0), &[], &|_| None),
            Err(ArrangeRefusal::NoRoom)
        );
        let start = store(&mediums(20));
        let before = layout(&start, &[]);
        let edit = LayoutEdit::Resize {
            item: address(&before, 0, "T6"),
            size: TileSize::Large.footprint(),
        };
        let (after, _) = edited(&start, &[], &edit, &mut Counter(0)).unwrap();
        let shown = layout(&after, &[]);
        assert_eq!(shown.pages.len(), 1, "a push never sends a tile to another page");
        let cell_of = |label: &str| {
            let index = labels(&shown, 0).iter().position(|name| name == label).expect("shown");
            let cell = shown.pages[0].cells[index];
            (cell.column, cell.row, cell.columns, cell.rows)
        };
        assert_eq!(cell_of("T6"), (8, 0, 4, 4), "shifted inward at the edge");
        for pushed in ["T5", "T11", "T12"] {
            assert_eq!(cell_of(pushed).1, 6, "{pushed} went to a free cell");
        }
        assert_eq!(cell_of("T1"), (0, 0, 2, 2), "an uncovered tile stays");
        assert_stored_invariants(&after);
    }

    #[test]
    fn deleting_a_page_moves_its_launcher_tiles_to_the_first_page() {
        let launchers = [launcher("launcher.Term", "Term")];
        let text = "[page.p1]\norder = 1\n[page.p2]\norder = 2\n\
        [tile.a]\nparent = page.p1\norder = 1\nsize = medium\ntarget = app:A!App\nlabel = A\n\
        [tile.b]\nparent = page.p2\norder = 1\nsize = medium\ntarget = app:B!App\nlabel = B\n\
        [tile.term]\nparent = page.p2\norder = 2\nsize = medium\ntarget = config:launcher.Term\n";
        let start = store(text);
        let edit = LayoutEdit::DeletePage {
            page: PageAddress {
                index: 1,
                record: Some("page.p2".to_owned()),
            },
        };
        let (after, operations) = edited(&start, &launchers, &edit, &mut Counter(0)).unwrap();
        assert!(operations.contains(&StoreOperation::RemoveRecord {
            section: "tile.b".to_owned()
        }));
        let shown = layout(&after, &launchers);
        assert_eq!(shown.pages.len(), 1);
        assert_eq!(labels(&shown, 0), ["A", "Term"]);
        assert_stored_invariants(&after);
        let only = LayoutEdit::DeletePage {
            page: PageAddress {
                index: 0,
                record: Some("page.p1".to_owned()),
            },
        };
        assert_eq!(
            arrange(
                after.start(),
                &launchers,
                &only,
                &mut Counter(9),
                &[],
                &|_| None
            ),
            Err(ArrangeRefusal::LastPage)
        );
    }

    #[test]
    fn a_hand_numbered_page_the_edit_does_not_touch_keeps_its_orders() {
        let text = "[page.p1]\norder = 1\n[page.p2]\norder = 2\n\
        [tile.a]\nparent = page.p1\norder = 10\nsize = medium\ntarget = app:A!App\nlabel = A\n\
        [tile.b]\nparent = page.p1\norder = 20\nsize = medium\ntarget = app:B!App\nlabel = B\n\
        [tile.c]\nparent = page.p2\norder = 1\nsize = medium\ntarget = app:C!App\nlabel = C\n\
        [tile.d]\nparent = page.p2\norder = 2\nsize = medium\ntarget = app:D!App\nlabel = D\n";
        let start = store(text);
        let before = layout(&start, &[]);
        let edit = LayoutEdit::Place {
            item: address(&before, 1, "D"),
            page: 1,
            cell: Some((0, 0)),
        };
        let (_, operations) = edited(&start, &[], &edit, &mut Counter(0)).unwrap();
        assert!(
            operations
                .iter()
                .all(|operation| !operation_names(operation, "tile.a")
                    && !operation_names(operation, "tile.b")),
            "{operations:?}"
        );
    }

    fn operation_names(operation: &StoreOperation, record: &str) -> bool {
        match operation {
            StoreOperation::SetKey { section, .. }
            | StoreOperation::RemoveKey { section, .. }
            | StoreOperation::InsertRecord { section, .. }
            | StoreOperation::RemoveRecord { section } => section == record,
        }
    }

    #[test]
    fn a_tile_whose_launcher_is_gone_keeps_its_place_when_its_page_is_renumbered() {
        let text = "[page.p1]\norder = 1\n\
        [tile.a]\nparent = page.p1\norder = 1\nsize = medium\ntarget = app:A!App\nlabel = A\n\
        [tile.gone]\nparent = page.p1\norder = 2\nsize = medium\ntarget = config:launcher.gone\n\
        [tile.b]\nparent = page.p1\norder = 3\nsize = medium\ntarget = app:B!App\nlabel = B\n";
        let start = store(text);
        let before = layout(&start, &[]);
        assert_eq!(labels(&before, 0), ["A", "B"]);
        let edit = LayoutEdit::Place {
            item: address(&before, 0, "A"),
            page: 0,
            cell: Some((4, 0)),
        };
        let (after, _) = edited(&start, &[], &edit, &mut Counter(0)).unwrap();
        assert_eq!(labels(&layout(&after, &[]), 0), ["B", "A"]);
        let back = [launcher("launcher.Gone", "Gone")];
        let returned = layout(&after, &back);
        assert_eq!(labels(&returned, 0), ["Gone", "B", "A"]);
        let gone = &returned.pages[0].cells[0];
        assert_eq!((gone.column, gone.row), (0, 0), "back at the first free cell");
        assert_stored_invariants(&after);
    }

    #[test]
    fn pinning_lands_at_the_end_of_the_page_or_the_next_with_room() {
        let start = store(FOUR_TILES);
        let edit = LayoutEdit::Pin {
            target: TileTarget::App("Photos!App".to_owned()),
            target_path: Some(r"C:\Photos.exe".to_owned()),
            label: "Photos".to_owned(),
            page: 0,
        };
        let (after, _) = edited(&start, &[], &edit, &mut Counter(0)).unwrap();
        let shown = layout(&after, &[]);
        assert_eq!(
            labels(&shown, 0),
            ["Mail", "Notes", "Music", "Files", "Photos"]
        );
        assert!(
            after
                .line_texts()
                .contains(&r"target_path = C:\Photos.exe".to_owned())
        );
        assert_stored_invariants(&after);
    }

    #[test]
    fn a_reset_removes_every_layout_record_and_the_seed_shows_again() {
        let text =
            format!("{FOUR_TILES}[command.c1]\nname = Build\nkind = open\ntarget = path:C:\\x\n");
        let start = store(&text);
        let arrangement = arrange(
            start.start(),
            &[],
            &LayoutEdit::Reset,
            &mut Counter(0),
            &[],
            &|_| None,
        )
        .unwrap();
        assert_eq!(
            arrangement.pin,
            Some(crate::config::settings::BackupPin::BeforeReset)
        );
        let (after, _) = start.with_operations(&arrangement.operations).unwrap();
        assert_eq!(
            labels(&layout(&after, &[]), 0),
            ["Files", "Settings", "Hexway settings"]
        );
        assert!(after.line_texts().contains(&"[command.c1]".to_owned()));
    }

    #[test]
    fn no_sequence_of_edits_but_an_unpin_loses_or_duplicates_a_tile() {
        let mut seed = 0x9E37_79B9_u32;
        let mut next = |bound: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % bound.max(1)
        };
        for round in 0..40 {
            let mut current = store(FOUR_TILES);
            let mut ids = Counter(round * 1000);
            let expected = targets(&layout(&current, &[]));
            for _ in 0..25 {
                let shown = layout(&current, &[]);
                let page = next(shown.pages.len());
                let items = &shown.pages[page].items;
                if items.is_empty() {
                    continue;
                }
                let index = next(items.len());
                let item = ItemAddress {
                    page,
                    index,
                    tab: None,
                    folder_index: None,
                    record: items[index].record().map(str::to_owned),
                };
                let other_index = next(items.len());
                let other = ItemAddress {
                    page,
                    index: other_index,
                    tab: None,
                    folder_index: None,
                    record: items[other_index].record().map(str::to_owned),
                };
                let edit = match next(7) {
                    0 => LayoutEdit::Place {
                        item,
                        page: next(shown.pages.len() + 1),
                        cell: [None, Some((next(12) as u32, next(8) as u32))][next(2)],
                    },
                    1 => LayoutEdit::MakeFolder {
                        target: other,
                        dragged: item,
                    },
                    2 => LayoutEdit::MoveIntoFolder {
                        item,
                        folder: other,
                        index: Some(next(3)),
                    },
                    3 => LayoutEdit::Resize {
                        item,
                        size: [
                            TileSize::Small,
                            TileSize::Medium,
                            TileSize::Wide,
                            TileSize::Large,
                        ][next(4)]
                            .footprint(),
                    },
                    4 => LayoutEdit::AddPage,
                    5 => LayoutEdit::DropEmptyPages { keep: None },
                    _ => LayoutEdit::RenameItem {
                        item,
                        name: "Renamed".to_owned(),
                    },
                };
                if let Ok((next_store, _)) = edited(&current, &[], &edit, &mut ids) {
                    current = next_store;
                    assert_stored_invariants(&current);
                }
            }
            assert_eq!(targets(&layout(&current, &[])), expected, "round {round}");
        }
    }

    #[test]
    fn a_tile_look_is_written_changed_and_removed_as_one_step_each() {
        use crate::config::start::{IconMode, TileAppearance, TileIcon};
        let mut ids = Counter(0);
        let current = store("[page.p]

[tile.a]
parent = page.p
target = url:https://x
");
        let shown = layout(&current, &[]);
        let look = TileAppearance {
            icon: Some(TileIcon::Image("9f3c0a17e2b4d861.png".to_owned())),
            mode: IconMode::Fill,
            focus: (64, 50),
            zoom: 140,
            ..TileAppearance::default()
        };
        let edit = LayoutEdit::SetAppearance {
            item: address(&shown, 0, "x"),
            appearance: look.clone(),
        };
        let (current, _) = edited(&current, &[], &edit, &mut ids).unwrap();
        let text = current.line_texts().join("
");
        for line in [
            "icon = image:9f3c0a17e2b4d861.png",
            "icon_mode = fill",
            "image_focus = 0.64, 0.5",
            "image_zoom = 1.4",
        ] {
            assert!(text.contains(line), "{line} in {text}");
        }
        let StartItem::Tile(tile) = &layout(&current, &[]).pages[0].items[0] else {
            panic!("a tile");
        };
        assert_eq!(tile.appearance, look);
        let reset = LayoutEdit::SetAppearance {
            item: address(&layout(&current, &[]), 0, "x"),
            appearance: TileAppearance::default(),
        };
        let (current, _) = edited(&current, &[], &reset, &mut ids).unwrap();
        let text = current.line_texts().join("
");
        assert!(!text.contains("icon") && !text.contains("image_"), "{text}");
    }

    #[test]
    fn a_seed_tile_given_a_look_is_written_with_it() {
        use crate::config::start::{TileAppearance, TileIcon};
        let mut ids = Counter(0);
        let current = store("");
        let shown = layout(&current, &[]);
        let edit = LayoutEdit::SetAppearance {
            item: address(&shown, 0, "Hexway settings"),
            appearance: TileAppearance {
                icon: Some(TileIcon::Glyph("bolt".to_owned())),
                plate: Some("slate".to_owned()),
                ..TileAppearance::default()
            },
        };
        let (current, _) = edited(&current, &[], &edit, &mut ids).unwrap();
        let text = current.line_texts().join("
");
        assert!(text.contains("icon = glyph:bolt") && text.contains("icon_plate = slate"));
        assert_stored_invariants(&current);
    }
}
