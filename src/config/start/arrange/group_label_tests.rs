//! Groups and labels at the file: a group's freeform size and a label read
//! and clamped as they are read, never written back by an edit elsewhere, and
//! written in their class's spelling when they are the edit's; a label's
//! parent; Reset taking every layout class while the first tiles depend
//! only on pages, folders and tiles; a new group or label, a label's text
//! and alignment, the full width, and the words a removed label is said in.
#[cfg(test)]
mod tests {
    use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
    use crate::config::settings::{SettingsStore, StoreOperation};
    use crate::config::start::{
        ArrangeRefusal, EditLabel, EditSaid, Footprint, IdSource, ItemAddress, ItemName, LabelAlign, LayoutEdit,
        PageAddress, StartItem, StartLayout, StartProblem, TileSize, arrange, resolve_start_layout,
    };

    /// Ids counting up from one.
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

    /// The lines of the record `name`, its header included.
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

    fn address(layout: &StartLayout, record: &str) -> ItemAddress {
        let index = layout.pages[0]
            .items
            .iter()
            .position(|item| item.record() == Some(record))
            .expect("shown on the first page");
        ItemAddress {
            page: 0,
            index,
            tab: None,
            folder_index: None,
            record: Some(record.to_owned()),
        }
    }

    /// A page as an older build would leave it: a group at a footprint no
    /// size has, and a label wider than the grid.
    const WRITTEN: &str = "[page.p1]\norder = 1\n\
        [folder.work]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 12x2\nname = Work\n\
        [tile.a]\nparent = folder.work\norder = 1\nsize = medium\ntarget = app:A!App\nlabel = A\n\
        [label.head]\nparent = page.p1\norder = 2\ncol = 0\nrow = 2\nsize = 99 x 1\ntext = Heading\nalign = center\n\
        [tile.b]\nparent = page.p1\norder = 3\ncol = 0\nrow = 3\nsize = medium\ntarget = app:B!App\nlabel = B\n";

    #[test]
    fn a_group_and_a_label_read_at_their_footprints_clamped_once_and_said() {
        let (store, diagnostics) = read(WRITTEN);
        let shown = layout(&store);
        let footprints: Vec<Footprint> = shown.pages[0].items.iter().map(StartItem::footprint).collect();
        assert_eq!(footprints, [Footprint::new(12, 2), Footprint::new(12, 1), Footprint::new(2, 2)]);
        let Some(StartItem::Label(label)) = shown.pages[0].items.get(1) else {
            panic!("the label shows second: {:?}", shown.pages[0].items);
        };
        assert_eq!((label.text.as_str(), label.align.token()), ("Heading", "center"));
        let clamped = diagnostics
            .iter()
            .filter(|diagnostic| matches!(&diagnostic.kind, DiagnosticKind::ValueOutOfRange { used, .. } if used == "12x1"))
            .count();
        assert_eq!(clamped, 1, "{diagnostics:?}");
        assert_eq!(shown.tiles().count(), 2, "a label holds no tile");
    }

    #[test]
    fn an_edit_elsewhere_leaves_a_freeform_group_and_a_clamped_label_byte_for_byte() {
        let (store, _) = read(WRITTEN);
        let moved = LayoutEdit::Place {
            item: address(&layout(&store), "tile.b"),
            page: 0,
            cell: Some((6, 4)),
        };
        let after = edited(&store, &moved).unwrap();
        for record in ["folder.work", "label.head", "tile.a"] {
            assert_eq!(record_lines(&after, record), record_lines(&store, record), "{record}");
        }
    }

    #[test]
    fn a_pushed_label_moves_its_cell_and_keeps_its_size_as_written() {
        let (store, _) = read(WRITTEN);
        let onto = LayoutEdit::Place {
            item: address(&layout(&store), "tile.b"),
            page: 0,
            cell: Some((0, 2)),
        };
        let after = edited(&store, &onto).unwrap();
        let lines = record_lines(&after, "label.head");
        assert!(lines.iter().any(|line| line == "size = 99 x 1"), "{lines:?}");
        assert!(!lines.iter().any(|line| line == "row = 2"), "the label was pushed: {lines:?}");
        assert_eq!(layout(&after).pages.len(), 1, "nothing left the page");
    }

    #[test]
    fn a_resize_writes_each_class_in_its_own_spelling_and_a_tile_keeps_its_sizes() {
        let (store, _) = read(WRITTEN);
        let resize = |record: &str, size: Footprint| LayoutEdit::Resize {
            item: address(&layout(&store), record),
            size,
        };
        let narrowed = edited(&store, &resize("folder.work", Footprint::new(6, 2))).unwrap();
        assert!(record_lines(&narrowed, "folder.work").contains(&"size = 6x2".to_owned()));
        let token = edited(&store, &resize("folder.work", Footprint::new(4, 2))).unwrap();
        assert!(record_lines(&token, "folder.work").contains(&"size = wide".to_owned()));
        let label = edited(&store, &resize("label.head", Footprint::new(1, 1))).unwrap();
        assert!(record_lines(&label, "label.head").contains(&"size = 2x1".to_owned()), "held at the least");
        let refused = arrange(store.start(), &[], &resize("tile.b", Footprint::new(3, 2)), &mut Counter(0), &[], &|_| None);
        assert_eq!(refused.err(), Some(ArrangeRefusal::NotAllowed));
        let wide = edited(&store, &resize("tile.b", TileSize::Wide.footprint())).unwrap();
        assert!(record_lines(&wide, "tile.b").contains(&"size = wide".to_owned()));
    }

    #[test]
    fn a_label_sits_on_a_page_only_and_one_without_its_page_is_kept_and_said() {
        let text = "[page.p1]\norder = 1\n\
            [folder.f]\nparent = page.p1\norder = 1\n\
            [label.in_group]\nparent = folder.f\ntext = No\n\
            [label.lost]\nparent = page.gone\ntext = Lost\n";
        let (store, diagnostics) = read(text);
        assert!(!layout(&store).pages[0].items.iter().any(|item| matches!(item, StartItem::Label(_))));
        let problems: Vec<&StartProblem> = diagnostics
            .iter()
            .filter_map(|diagnostic| match &diagnostic.kind {
                DiagnosticKind::StartRecord { problem, .. } => Some(problem),
                _ => None,
            })
            .collect();
        assert!(problems.iter().any(|problem| matches!(problem, StartProblem::BadParent { .. })), "{problems:?}");
        assert!(problems.iter().any(|problem| matches!(problem, StartProblem::OrphansOf { count: 1 })), "{problems:?}");
        assert!(store.line_texts().iter().any(|line| line == "[label.lost]"), "kept in the file");
    }

    #[test]
    fn reset_takes_every_layout_class_and_labels_alone_never_hide_the_first_tiles() {
        let (store, _) = read(WRITTEN);
        let after = edited(&store, &LayoutEdit::Reset).unwrap();
        for record in ["page.p1", "folder.work", "tile.a", "label.head", "tile.b"] {
            assert!(record_lines(&after, record).is_empty(), "{record} removed");
        }
        assert!(after.start().shows_seed());
        let (only_labels, _) = read("[label.left]\nparent = page.gone\ntext = Left behind\n");
        assert!(only_labels.start().shows_seed(), "an older build's Reset leaves labels behind");
    }

    #[test]
    fn ungroup_puts_every_tile_back_on_the_page_where_the_group_stood() {
        let text = "[page.p1]\norder = 1\n\
            [folder.g]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 12x2\nname = Work\n\
            [tile.a]\nparent = folder.g\norder = 1\nsize = medium\ntarget = app:A!App\n\
            [tile.b]\nparent = folder.g\norder = 2\nsize = wide\ntarget = app:B!App\n\
            [tile.c]\nparent = page.p1\norder = 2\ncol = 0\nrow = 2\nsize = medium\ntarget = app:C!App\n";
        let (store, _) = read(text);
        let ungroup = LayoutEdit::Ungroup {
            item: address(&layout(&store), "folder.g"),
        };
        let arrangement = arrange(store.start(), &[], &ungroup, &mut Counter(0), &[], &|_| None).unwrap();
        assert!(matches!(
            arrangement.announcement.as_slice(),
            [crate::config::start::EditSaid::Ungrouped { count: 2, page: 1, .. }]
        ));
        let after = store.with_operations(&arrangement.operations).unwrap().0;
        assert!(record_lines(&after, "folder.g").is_empty(), "the group is gone");
        let shown = layout(&after);
        let cell_of = |record: &str| {
            let index = shown.pages[0].items.iter().position(|item| item.record() == Some(record)).expect("on the page");
            let cell = shown.pages[0].cells[index];
            (cell.column, cell.row, cell.columns)
        };
        assert_eq!(cell_of("tile.a"), (0, 0, 2), "the first where the group stood");
        assert_eq!(cell_of("tile.b").2, 4, "each at its own size");
        assert_eq!(cell_of("tile.c"), (0, 2, 2), "nothing else moved");
        let (empty, _) = read("[page.p1]\norder = 1\n[folder.e]\nparent = page.p1\norder = 1\nname = Empty\n");
        let gone = LayoutEdit::Ungroup {
            item: address(&layout(&empty), "folder.e"),
        };
        assert!(record_lines(&edited(&empty, &gone).unwrap(), "folder.e").is_empty(), "an empty group comes apart too");
        let tile = LayoutEdit::Ungroup {
            item: address(&layout(&store), "tile.c"),
        };
        let refused = arrange(store.start(), &[], &tile, &mut Counter(0), &[], &|_| None);
        assert_eq!(refused.err(), Some(ArrangeRefusal::NotAllowed));
    }

    #[test]
    fn deleting_a_page_takes_its_group_and_its_label_with_it() {
        let text = format!("{WRITTEN}[page.p2]\norder = 2\n");
        let (store, _) = read(&text);
        let delete = LayoutEdit::DeletePage {
            page: PageAddress {
                index: 0,
                record: Some("page.p1".to_owned()),
            },
        };
        let arrangement = arrange(store.start(), &[], &delete, &mut Counter(0), &[], &|_| None).unwrap();
        for record in ["folder.work", "label.head", "tile.a"] {
            let removed = StoreOperation::RemoveRecord { section: record.to_owned() };
            assert!(arrangement.operations.contains(&removed), "{record}: {:?}", arrangement.operations);
        }
    }

    /// A page of one medium tile in the top-left corner.
    const ONE_TILE: &str = "[page.p1]\norder = 1\n\
        [tile.a]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = app:A!App\nlabel = A\n";

    /// The cell and footprint of the page item that is not `tile.a`.
    fn made_item(shown: &StartLayout) -> (u32, u32, u32, u32) {
        let index = shown.pages[0]
            .items
            .iter()
            .position(|item| item.record() != Some("tile.a"))
            .expect("the new item shows");
        let cell = shown.pages[0].cells[index];
        (cell.column, cell.row, cell.columns, cell.rows)
    }

    #[test]
    fn a_new_group_and_a_new_label_land_where_asked_and_open_their_name_field() {
        let (store, _) = read(ONE_TILE);
        let group = LayoutEdit::AddGroup { page: 0, cell: Some((6, 2)) };
        let arrangement = arrange(store.start(), &[], &group, &mut Counter(0), &[], &|_| None).unwrap();
        assert_eq!(arrangement.label, EditLabel::AddGroup);
        assert!(arrangement.to_name.is_some(), "its name field opens");
        let after = store.with_operations(&arrangement.operations).unwrap().0;
        let shown = layout(&after);
        assert!(matches!(shown.pages[0].items.last(), Some(StartItem::Folder { .. })));
        assert_eq!(made_item(&shown), (6, 2, 2, 2), "an empty group of medium size at the cell asked");

        let label = LayoutEdit::AddLabel { page: 0, cell: None, text: "Work".to_owned() };
        let arrangement = arrange(store.start(), &[], &label, &mut Counter(0), &[], &|_| None).unwrap();
        assert_eq!(arrangement.label, EditLabel::AddLabel);
        assert!(arrangement.to_name.is_some());
        let shown = layout(&store.with_operations(&arrangement.operations).unwrap().0);
        let Some(StartItem::Label(made)) = shown.pages[0].items.iter().find(|item| matches!(item, StartItem::Label(_)))
        else {
            panic!("the label shows: {:?}", shown.pages[0].items);
        };
        assert_eq!((made.text.as_str(), made.size), ("Work", Footprint::new(4, 1)));
        assert_eq!(made_item(&shown).1, 0, "at the first free place, beside the tile");
    }

    #[test]
    fn a_label_takes_new_text_and_its_alignment_but_never_an_empty_text() {
        let (store, _) = read(WRITTEN);
        let item = address(&layout(&store), "label.head");
        let renamed = LayoutEdit::RenameItem { item: item.clone(), name: "Tools".to_owned() };
        let arrangement = arrange(store.start(), &[], &renamed, &mut Counter(0), &[], &|_| None).unwrap();
        assert_eq!(arrangement.label, EditLabel::EditText(ItemName::Own("Heading".to_owned())));
        let after = store.with_operations(&arrangement.operations).unwrap().0;
        assert!(record_lines(&after, "label.head").iter().any(|line| line == "text = Tools"));
        let emptied = LayoutEdit::RenameItem { item: item.clone(), name: "  ".to_owned() };
        assert_eq!(edited(&store, &emptied).err(), Some(ArrangeRefusal::NothingChanged));

        let right = LayoutEdit::AlignLabel { item: item.clone(), align: LabelAlign::Right };
        let after = edited(&store, &right).unwrap();
        assert!(record_lines(&after, "label.head").iter().any(|line| line == "align = right"));
        let same = LayoutEdit::AlignLabel { item, align: LabelAlign::Center };
        assert_eq!(edited(&store, &same).err(), Some(ArrangeRefusal::NothingChanged));
        let tile = LayoutEdit::AlignLabel { item: address(&layout(&store), "tile.b"), align: LabelAlign::Right };
        assert_eq!(edited(&store, &tile).err(), Some(ArrangeRefusal::NotAllowed));
    }

    #[test]
    fn full_width_takes_the_whole_grid_from_the_first_column_and_only_for_a_group_or_a_label() {
        let text = "[page.p1]\norder = 1\n\
            [label.l]\nparent = page.p1\norder = 1\ncol = 2\nrow = 0\nsize = 4x2\ntext = Wide\n\
            [tile.a]\nparent = page.p1\norder = 2\ncol = 8\nrow = 0\nsize = medium\ntarget = app:A!App\nlabel = A\n";
        let (store, _) = read(text);
        let wide = LayoutEdit::FullWidth { item: address(&layout(&store), "label.l") };
        let after = edited(&store, &wide).unwrap();
        let shown = layout(&after);
        assert_eq!(made_item(&shown), (0, 0, 12, 2), "its rows kept");
        assert_eq!(edited(&after, &LayoutEdit::FullWidth { item: address(&shown, "label.l") }).err(), Some(ArrangeRefusal::NothingChanged));
        assert_eq!(shown.tiles().count(), 1, "the tile it covered was pushed, not lost");
        let tile = LayoutEdit::FullWidth { item: address(&layout(&store), "tile.a") };
        assert_eq!(edited(&store, &tile).err(), Some(ArrangeRefusal::NotAllowed));
    }

    #[test]
    fn a_group_takes_tiles_only_never_a_label_or_another_group() {
        let text = format!("{WRITTEN}[folder.other]\nparent = page.p1\norder = 4\ncol = 6\nrow = 4\nsize = medium\nname = Other\n");
        let (store, _) = read(&text);
        let shown = layout(&store);
        for record in ["label.head", "folder.other"] {
            let into = LayoutEdit::MoveIntoFolder {
                item: address(&shown, record),
                folder: address(&shown, "folder.work"),
                index: None,
            };
            assert_eq!(edited(&store, &into).err(), Some(ArrangeRefusal::NotAllowed), "{record}");
        }
    }

    #[test]
    fn removing_a_label_names_it_and_removing_a_divider_says_a_divider() {
        let (store, _) = read(WRITTEN);
        let remove = LayoutEdit::Remove { item: address(&layout(&store), "label.head") };
        let arrangement = arrange(store.start(), &[], &remove, &mut Counter(0), &[], &|_| None).unwrap();
        let heading = ItemName::Own("Heading".to_owned());
        assert_eq!(arrangement.label, EditLabel::RemoveLabel(heading.clone()));
        assert_eq!(arrangement.announcement, [EditSaid::RemovedLabel(heading)]);

        let (divided, _) = read("[page.p1]\norder = 1\n[label.d]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 4x1\n");
        let remove = LayoutEdit::Remove { item: address(&layout(&divided), "label.d") };
        let arrangement = arrange(divided.start(), &[], &remove, &mut Counter(0), &[], &|_| None).unwrap();
        assert_eq!(arrangement.label, EditLabel::RemoveDivider);
        assert_eq!(arrangement.announcement, [EditSaid::RemovedDivider]);
    }
}
