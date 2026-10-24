//! Tab panels at the file: each tab's items read on their own cells, the
//! allowed places closed and every refusal kept in the file, a panel with no
//! tab showing one that the next edit writes, nothing a tab has no room for
//! hidden, no footprint making the reader spin, and the edits only a panel
//! takes (into a tab, a tab added, renamed, moved and taken apart, the panel
//! taken apart and resized) never losing an item.
#[cfg(test)]
mod tests {
    use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
    use crate::config::settings::SettingsStore;
    use crate::config::start::{
        ArrangeRefusal, EditSaid, Footprint, IdSource, ItemAddress, LayoutEdit, StartItem, StartLayout,
        StartPanel, StartProblem, TabAddress, TabSpot, arrange, resolve_start_layout,
    };

    struct Counter(u64);

    impl IdSource for Counter {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    fn read(text: &str) -> (SettingsStore, Vec<Diagnostic>) {
        let mut diagnostics = Vec::new();
        let store = SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics).expect("decodes");
        (store, diagnostics)
    }

    fn edited(current: &SettingsStore, edit: &LayoutEdit) -> Result<SettingsStore, ArrangeRefusal> {
        let arrangement = arrange(current.start(), &[], edit, &mut Counter(0), &[], &|_| None)?;
        Ok(current.with_operations(&arrangement.operations).expect("the step applies").0)
    }

    fn layout(current: &SettingsStore) -> StartLayout {
        resolve_start_layout(current.start(), &[])
    }

    fn record_lines(current: &SettingsStore, name: &str) -> Vec<String> {
        let header = format!("[{name}]");
        let lines = current.line_texts();
        let Some(start) = lines.iter().position(|line| line.trim() == header) else {
            return Vec::new();
        };
        let end = lines[start + 1..]
            .iter()
            .position(|line| line.trim_start().starts_with('['))
            .map_or(lines.len(), |offset| start + 1 + offset);
        lines[start..end].to_vec()
    }

    fn panel(layout: &StartLayout) -> (usize, &StartPanel) {
        layout.pages[0]
            .items
            .iter()
            .enumerate()
            .find_map(|(index, item)| match item {
                StartItem::Panel(panel) => Some((index, panel)),
                _ => None,
            })
            .expect("a panel on the first page")
    }

    fn page_address(layout: &StartLayout, record: &str) -> ItemAddress {
        let index = layout.pages[0]
            .items
            .iter()
            .position(|item| item.record() == Some(record))
            .expect("on the first page");
        ItemAddress {
            page: 0,
            index,
            tab: None,
            folder_index: None,
            record: Some(record.to_owned()),
        }
    }

    fn tab_address(layout: &StartLayout, tab: usize) -> TabAddress {
        let (_, shown) = panel(layout);
        TabAddress {
            panel: page_address(layout, &shown.record),
            index: tab,
            record: shown.tabs[tab].record.clone(),
        }
    }

    fn inner_address(layout: &StartLayout, tab: usize, record: &str) -> ItemAddress {
        let (index, shown) = panel(layout);
        let inner = shown.tabs[tab]
            .items
            .iter()
            .position(|item| item.record() == Some(record))
            .expect("in the tab");
        ItemAddress {
            page: 0,
            index,
            tab: Some(TabSpot { tab, index: inner }),
            folder_index: None,
            record: Some(record.to_owned()),
        }
    }

    fn tile(id: &str, parent: &str, order: u32, cell: (u32, u32), size: &str) -> String {
        format!(
            "[tile.{id}]\nparent = {parent}\norder = {order}\ncol = {}\nrow = {}\nsize = {size}\ntarget = app:{id}!App\nlabel = {id}\n",
            cell.0, cell.1
        )
    }

    /// A page with a 6 x 4 panel of two tabs, and a tile beside it.
    fn written() -> String {
        let mut text = String::from(
            "[page.p1]\norder = 1\n\
             [container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 6x4\n\
             [tab.one]\nparent = container.c\norder = 1\nname = Proton\n\
             [tab.two]\nparent = container.c\norder = 2\n\
             [folder.g]\nparent = tab.two\norder = 1\ncol = 2\nrow = 0\nsize = medium\nname = Mail\n\
             [label.l]\nparent = tab.two\norder = 2\ncol = 0\nrow = 2\nsize = 6x1\ntext = Below\n",
        );
        text.push_str(&tile("mail", "tab.one", 1, (0, 0), "medium"));
        text.push_str(&tile("drive", "tab.one", 2, (2, 0), "medium"));
        text.push_str(&tile("pass", "tab.one", 3, (0, 2), "small"));
        text.push_str(&tile("inside", "folder.g", 1, (0, 0), "medium"));
        text.push_str(&tile("page", "page.p1", 2, (6, 0), "medium"));
        text
    }

    #[test]
    fn a_panel_reads_its_tabs_in_order_each_item_at_its_own_cell() {
        let (store, diagnostics) = read(&written());
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let shown = layout(&store);
        let (_, panel) = panel(&shown);
        assert_eq!(panel.size, Footprint::new(6, 4));
        let names: Vec<&str> = panel.tabs.iter().map(|tab| tab.name.as_str()).collect();
        assert_eq!(names, ["Proton", ""], "a tab with no name is worded by its place");
        let cells: Vec<(u32, u32)> = panel.tabs[0].cells.iter().map(|cell| (cell.column, cell.row)).collect();
        assert_eq!(cells, [(0, 0), (2, 0), (0, 2)]);
        assert_eq!(shown.tiles().count(), 5, "every tile, a hidden tab's and a group's in it included");
        assert_eq!(shown.pages.len(), 1);
    }

    #[test]
    fn a_panel_with_no_tab_shows_one_and_the_next_edit_writes_it() {
        let text = format!(
            "[page.p1]\norder = 1\n[container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 4x3\n{}",
            tile("page", "page.p1", 2, (6, 0), "medium")
        );
        let (store, _) = read(&text);
        let shown = layout(&store);
        assert_eq!(panel(&shown).1.tabs.len(), 1);
        assert_eq!(panel(&shown).1.tabs[0].record, None);
        let moved = LayoutEdit::Place {
            item: page_address(&shown, "tile.page"),
            page: 0,
            cell: Some((8, 0)),
        };
        let after = edited(&store, &moved).unwrap();
        let tab = after.line_texts().iter().position(|line| line.starts_with("[tab."));
        let tab = tab.map(|start| after.line_texts()[start..start + 3].to_vec());
        assert_eq!(tab.map(|lines| lines[1].clone()).as_deref(), Some("parent = container.c"));
        assert_eq!(panel(&layout(&after)).1.tabs.len(), 1, "still one tab, now written");
    }

    #[test]
    fn records_in_places_a_panel_does_not_allow_are_refused_said_and_kept() {
        let text = "[page.p1]\norder = 1\n\
            [container.c]\nparent = page.p1\norder = 1\n\
            [tab.t]\nparent = container.c\norder = 1\n\
            [container.nested]\nparent = tab.t\n\
            [container.in_group]\nparent = folder.x\n\
            [tab.on_page]\nparent = page.p1\n\
            [tile.in_panel]\nparent = container.c\ntarget = app:A!App\n\
            [tab.lost]\nparent = container.gone\n\
            [tile.lost]\nparent = tab.lost\ntarget = app:B!App\n";
        let (store, diagnostics) = read(text);
        let problems: Vec<String> = diagnostics
            .iter()
            .filter_map(|diagnostic| match &diagnostic.kind {
                DiagnosticKind::StartRecord { record, problem } => Some(format!("{record}: {problem:?}")),
                _ => None,
            })
            .collect();
        let has = |record: &str, problem: fn(&StartProblem) -> bool| {
            diagnostics.iter().any(|diagnostic| {
                matches!(&diagnostic.kind, DiagnosticKind::StartRecord { record: found, problem: said }
                    if found == record && problem(said))
            })
        };
        assert!(has("container.nested", |said| matches!(said, StartProblem::PanelInPanel { .. })), "{problems:?}");
        assert!(has("container.in_group", |said| matches!(said, StartProblem::PanelInPanel { .. })), "{problems:?}");
        assert!(has("tab.on_page", |said| matches!(said, StartProblem::BadParent { .. })), "{problems:?}");
        assert!(has("tile.in_panel", |said| matches!(said, StartProblem::BadParent { .. })), "{problems:?}");
        assert!(has("container.gone", |said| matches!(said, StartProblem::OrphansOf { .. })), "{problems:?}");
        assert!(has("tab.lost", |said| matches!(said, StartProblem::OrphansOf { .. })), "{problems:?}");
        let shown = layout(&store);
        assert_eq!(shown.pages[0].items.len(), 1, "only the usable panel shows");
        assert_eq!(shown.tiles().count(), 0);
        let renamed = LayoutEdit::RenamePage {
            page: crate::config::start::PageAddress {
                index: 0,
                record: Some("page.p1".to_owned()),
            },
            name: "Mine".to_owned(),
        };
        let after = edited(&store, &renamed).unwrap();
        for record in ["container.nested", "container.in_group", "tab.on_page", "tile.in_panel", "tab.lost", "tile.lost"] {
            assert_eq!(record_lines(&after, record), record_lines(&store, record), "{record} kept as written");
        }
    }

    #[test]
    fn no_footprint_makes_the_reader_spin_and_nothing_a_tab_cannot_hold_is_hidden() {
        for (columns, rows) in [(0, 0), (1, 1), (3, 2), (4, 3), (12, 8), (13, 9), (99_999, 99_999)] {
            let mut text = format!(
                "[page.p1]\norder = 1\n[container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = {columns}x{rows}\n\
                 [tab.t]\nparent = container.c\norder = 1\n"
            );
            for index in 0..12 {
                text.push_str(&tile(&format!("t{index}"), "tab.t", index + 1, (index * 2 % 12, index / 6 * 2), "large"));
            }
            text.push_str(&tile("huge", "tab.t", 99, (u32::MAX - 1, u32::MAX - 1), "medium"));
            let (store, _) = read(&text);
            let shown = layout(&store);
            let size = panel(&shown).1.size;
            assert!((4..=12).contains(&size.columns) && (3..=12).contains(&size.rows), "{size:?}");
            assert_eq!(shown.tiles().count(), 13, "{columns} x {rows}: every tile shows somewhere");
            let tab = &panel(&shown).1.tabs[0];
            assert!(tab.cells.iter().all(|cell| cell.column + cell.columns <= size.columns && cell.row + cell.rows < size.rows));
            assert_eq!(shown.notice.evicted, 13 - tab.items.len(), "{columns} x {rows}: what left the tab is said");
        }
    }

    #[test]
    fn an_item_goes_into_a_tab_at_a_cell_or_its_first_free_one_and_a_full_tab_refuses() {
        let (store, _) = read(&written());
        let shown = layout(&store);
        let at_cell = LayoutEdit::PlaceInTab {
            item: page_address(&shown, "tile.page"),
            tab: tab_address(&shown, 0),
            cell: Some((4, 0)),
        };
        let after = edited(&store, &at_cell).unwrap();
        let lines = record_lines(&after, "tile.page");
        for line in ["parent = tab.one", "col = 4", "row = 0"] {
            assert!(lines.iter().any(|written| written == line), "{line} in {lines:?}");
        }
        assert_eq!(record_lines(&after, "tile.mail"), record_lines(&store, "tile.mail"), "nothing it did not cover moved");
        let first_free = LayoutEdit::PlaceInTab {
            item: page_address(&shown, "tile.page"),
            tab: tab_address(&shown, 0),
            cell: None,
        };
        let after = layout(&edited(&store, &first_free).unwrap());
        let (_, tabbed) = panel(&after);
        let placed = tabbed.tabs[0].items.iter().position(|item| item.record() == Some("tile.page")).expect("in the tab");
        assert_eq!((tabbed.tabs[0].cells[placed].column, tabbed.tabs[0].cells[placed].row), (4, 0));
        let full = format!(
            "[page.p1]\norder = 1\n[container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 4x3\n\
             [tab.t]\nparent = container.c\norder = 1\n{}{}{}",
            tile("a", "tab.t", 1, (0, 0), "medium"),
            tile("b", "tab.t", 2, (2, 0), "medium"),
            tile("page", "page.p1", 2, (6, 0), "medium"),
        );
        let (store, _) = read(&full);
        let shown = layout(&store);
        let into = LayoutEdit::PlaceInTab {
            item: page_address(&shown, "tile.page"),
            tab: tab_address(&shown, 0),
            cell: None,
        };
        assert_eq!(edited(&store, &into).err(), Some(ArrangeRefusal::NoRoom));
        let panel_into_itself = LayoutEdit::PlaceInTab {
            item: page_address(&shown, "container.c"),
            tab: tab_address(&shown, 0),
            cell: None,
        };
        assert_eq!(edited(&store, &panel_into_itself).err(), Some(ArrangeRefusal::NotAllowed));
    }

    #[test]
    fn an_item_moves_out_of_a_tab_onto_the_page_and_its_tab_keeps_the_rest() {
        let (store, _) = read(&written());
        let shown = layout(&store);
        let out = LayoutEdit::Place {
            item: inner_address(&shown, 0, "tile.drive"),
            page: 0,
            cell: Some((8, 0)),
        };
        let after = edited(&store, &out).unwrap();
        assert!(record_lines(&after, "tile.drive").iter().any(|line| line == "parent = page.p1"));
        assert_eq!(layout(&after).tiles().count(), 5);
        assert_eq!(panel(&layout(&after)).1.tabs[0].items.len(), 2);
    }

    #[test]
    fn taking_a_tab_or_the_panel_apart_never_loses_an_item() {
        let (store, _) = read(&written());
        let shown = layout(&store);
        let before = shown.tiles().count();
        let removed = arrange(store.start(), &[], &LayoutEdit::RemoveTab { tab: tab_address(&shown, 0) }, &mut Counter(0), &[], &|_| None).unwrap();
        assert!(matches!(&removed.announcement[0], EditSaid::RemovedTab { count: 3, page: 1, .. }), "{:?}", removed.announcement);
        let after = store.with_operations(&removed.operations).unwrap().0;
        assert_eq!(layout(&after).tiles().count(), before);
        assert!(record_lines(&after, "tab.one").is_empty());
        assert_eq!(panel(&layout(&after)).1.tabs.len(), 1);
        let whole = LayoutEdit::Remove {
            item: page_address(&shown, "container.c"),
        };
        let after = edited(&store, &whole).unwrap();
        let shown_after = layout(&after);
        assert_eq!(shown_after.tiles().count(), before, "every tile back on the page");
        assert!(shown_after.pages.iter().flat_map(|page| &page.items).all(|item| !matches!(item, StartItem::Panel(_))));
        assert!(record_lines(&after, "container.c").is_empty() && record_lines(&after, "tab.two").is_empty());
        assert!(!record_lines(&after, "label.l").is_empty(), "a label in a tab goes back too");
        let only = format!(
            "[page.p1]\norder = 1\n[container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 4x3\n\
             [tab.t]\nparent = container.c\norder = 1\n{}",
            tile("a", "tab.t", 1, (0, 0), "medium")
        );
        let (store, _) = read(&only);
        let last = LayoutEdit::RemoveTab { tab: tab_address(&layout(&store), 0) };
        let after = edited(&store, &last).unwrap();
        assert!(record_lines(&after, "container.c").is_empty(), "the only tab takes its panel with it");
        assert_eq!(layout(&after).tiles().count(), 1);
    }

    #[test]
    fn taking_a_panel_apart_on_a_full_page_carries_what_has_no_room_to_the_next_page() {
        let mut text = String::from(
            "[page.p1]\norder = 1\n[container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 12x12\n\
             [tab.a]\nparent = container.c\norder = 1\n[tab.b]\nparent = container.c\norder = 2\n",
        );
        for index in 0..30 {
            let parent = if index < 15 { "tab.a" } else { "tab.b" };
            text.push_str(&tile(&format!("t{index}"), parent, index + 1, (index % 15 / 5 * 4, index % 5 * 2), "wide"));
        }
        let (store, _) = read(&text);
        let shown = layout(&store);
        let removed = arrange(store.start(), &[], &LayoutEdit::Remove { item: page_address(&shown, "container.c") }, &mut Counter(0), &[], &|_| None).unwrap();
        let EditSaid::RemovedPanel { count, pages } = &removed.announcement[0] else {
            panic!("{:?}", removed.announcement);
        };
        assert_eq!(*count, 30);
        assert_eq!(pages, &vec![1, 2]);
        let after = store.with_operations(&removed.operations).unwrap().0;
        assert_eq!(layout(&after).tiles().count(), 30);
    }

    #[test]
    fn a_panel_shrinks_only_to_what_its_tabs_hold_and_grows_as_a_group_does() {
        let (store, _) = read(&written());
        let shown = layout(&store);
        let resize = |columns, rows| LayoutEdit::Resize {
            item: page_address(&shown, "container.c"),
            size: Footprint::new(columns, rows),
        };
        assert_eq!(edited(&store, &resize(4, 4)).err(), Some(ArrangeRefusal::TooSmall), "the drive tile needs 4 columns, the label 6");
        assert_eq!(edited(&store, &resize(6, 3)).err(), Some(ArrangeRefusal::TooSmall), "the label needs a third row");
        let grown = edited(&store, &resize(8, 5)).unwrap();
        assert!(record_lines(&grown, "container.c").iter().any(|line| line == "size = 8x5"));
        assert_eq!(layout(&grown).tiles().count(), 5, "the tile it covered was pushed, not lost");
    }

    #[test]
    fn tabs_are_added_renamed_through_the_normalization_and_moved() {
        let (store, _) = read(&written());
        let shown = layout(&store);
        let added = arrange(store.start(), &[], &LayoutEdit::AddTab { panel: page_address(&shown, "container.c") }, &mut Counter(0), &[], &|_| None).unwrap();
        let named = added.to_name_tab.expect("its name field opens");
        assert_eq!(named.index, 2);
        assert!(named.record.is_some(), "addressed by its new record");
        let after = store.with_operations(&added.operations).unwrap().0;
        assert_eq!(panel(&layout(&after)).1.tabs.len(), 3);
        let renamed = edited(&store, &LayoutEdit::RenameTab { tab: tab_address(&shown, 1), name: "  Web\r\n& Storage ".to_owned() }).unwrap();
        assert!(record_lines(&renamed, "tab.two").iter().any(|line| line == "name = Web  & Storage"));
        let cleared = edited(&store, &LayoutEdit::RenameTab { tab: tab_address(&shown, 0), name: " ".to_owned() }).unwrap();
        assert!(!record_lines(&cleared, "tab.one").iter().any(|line| line.starts_with("name")));
        let moved = edited(&store, &LayoutEdit::MoveTab { tab: tab_address(&shown, 0), to: 1 }).unwrap();
        let names: Vec<String> = panel(&layout(&moved)).1.tabs.iter().map(|tab| tab.name.clone()).collect();
        assert_eq!(names, ["", "Proton"]);
        let stale = TabAddress {
            record: Some("tab.other".to_owned()),
            ..tab_address(&shown, 0)
        };
        assert_eq!(edited(&store, &LayoutEdit::MoveTab { tab: stale, to: 1 }).err(), Some(ArrangeRefusal::Stale));
    }

    #[test]
    fn a_new_panel_lands_with_one_tab_its_name_field_open_and_reset_takes_every_class() {
        let (store, _) = read(&written());
        let made = arrange(store.start(), &[], &LayoutEdit::AddPanel { page: 0, cell: None }, &mut Counter(0), &[], &|_| None).unwrap();
        let named = made.to_name_tab.expect("its tab's name field opens");
        assert_eq!(named.index, 0);
        let after = store.with_operations(&made.operations).unwrap().0;
        let panels = layout(&after).pages[0].items.iter().filter(|item| matches!(item, StartItem::Panel(_))).count();
        assert_eq!(panels, 2);
        let reset = edited(&after, &LayoutEdit::Reset).unwrap();
        assert!(!reset.line_texts().iter().any(|line| line.starts_with("[container.") || line.starts_with("[tab.")));
        let (only_panels, _) = read("[container.c]\nparent = page.gone\n[tab.t]\nparent = container.c\n");
        assert!(only_panels.start().shows_seed(), "an older build's Reset leaves panels; the first tiles show");
    }

    #[test]
    fn full_width_in_a_tab_takes_the_tabs_own_width() {
        let (store, _) = read(&written());
        let wide = LayoutEdit::FullWidth { item: inner_address(&layout(&store), 1, "folder.g") };
        let after = edited(&store, &wide).unwrap();
        let shown = layout(&after);
        let two = &panel(&shown).1.tabs[1];
        let at = two.items.iter().position(|item| item.record() == Some("folder.g")).expect("still in its tab");
        let cell = two.cells[at];
        assert_eq!((cell.column, cell.columns, cell.rows), (0, 6, 2), "the 6 x 4 panel's tab is 6 wide");
        let again = LayoutEdit::FullWidth { item: inner_address(&shown, 1, "folder.g") };
        assert_eq!(edited(&after, &again).err(), Some(ArrangeRefusal::NothingChanged));
    }

    #[test]
    fn ungrouping_in_a_full_tab_shows_every_tile_and_the_rest_go_on_the_page() {
        let mut text = String::from(
            "[page.p1]\norder = 1\n\
             [container.c]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 4x3\n\
             [tab.t]\nparent = container.c\norder = 1\n\
             [folder.g]\nparent = tab.t\norder = 1\ncol = 0\nrow = 0\nsize = medium\nname = Three\n",
        );
        for (order, id) in ["a", "b", "c"].into_iter().enumerate() {
            text.push_str(&format!(
                "[tile.{id}]\nparent = folder.g\norder = {}\nsize = medium\ntarget = app:{id}!App\nlabel = {id}\n",
                order + 1
            ));
        }
        text.push_str(&tile("full", "tab.t", 2, (2, 0), "medium"));
        let (store, diagnostics) = read(&text);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let apart = LayoutEdit::Ungroup { item: inner_address(&layout(&store), 0, "folder.g") };
        let after = edited(&store, &apart).unwrap();
        let shown = layout(&after);
        let mut tiles: Vec<String> = shown.tiles().filter_map(|tile| tile.record.clone()).collect();
        tiles.sort();
        assert_eq!(tiles, ["tile.a", "tile.b", "tile.c", "tile.full"], "every tile is still shown");
        for page in &shown.pages {
            assert!(page.cells.iter().all(|cell| cell.column + cell.columns <= 12 && cell.row + cell.rows <= 8));
        }
        let tab = &panel(&shown).1.tabs[0];
        assert!(tab.cells.iter().all(|cell| cell.column + cell.columns <= 4 && cell.row + cell.rows <= 2));
        let on_page = ["tile.a", "tile.b", "tile.c"]
            .into_iter()
            .filter(|record| record_lines(&after, record).iter().any(|line| line == "parent = page.p1"))
            .count();
        assert!(on_page >= 1, "the tab has room for one; the rest go on the page");
    }

    #[test]
    fn a_tile_placed_over_a_panel_is_refused_and_a_panel_still_pushes_what_it_covers() {
        let (store, _) = read(&written());
        let onto = LayoutEdit::Place {
            item: page_address(&layout(&store), "tile.page"),
            page: 0,
            cell: Some((4, 0)),
        };
        assert_eq!(edited(&store, &onto).map(|_| ()), Err(ArrangeRefusal::NoRoom), "a tile never pushes a panel");
        let (index, _) = panel(&layout(&store));
        let panel_address = ItemAddress {
            page: 0,
            index,
            tab: None,
            folder_index: None,
            record: Some("container.c".to_owned()),
        };
        let over = LayoutEdit::Place { item: panel_address, page: 0, cell: Some((2, 0)) };
        let after = layout(&edited(&store, &over).expect("a panel pushes"));
        let (index, _) = panel(&after);
        assert_eq!((after.pages[0].cells[index].column, after.pages[0].cells[index].row), (2, 0));
    }

    #[test]
    fn an_edit_elsewhere_leaves_every_panel_line_as_an_older_build_wrote_it() {
        let text = written().replace("[tab.two]\n", "[tab.two]\n; kept\n").replace("size = 6x4", "size = 6 X 4");
        let (store, _) = read(&text);
        let moved = LayoutEdit::Place {
            item: page_address(&layout(&store), "tile.page"),
            page: 0,
            cell: Some((8, 4)),
        };
        let after = edited(&store, &moved).unwrap();
        for record in ["container.c", "tab.one", "tab.two", "folder.g", "label.l", "tile.mail", "tile.drive", "tile.pass", "tile.inside"] {
            assert_eq!(record_lines(&after, record), record_lines(&store, record), "{record}");
        }
    }
}
