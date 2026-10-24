//! Layout edits as the application commits them: through the settings
//! session and the undo history, with the writer's debounce modelled (it
//! holds the newest snapshot it was handed and saves that one only, and a
//! save against a file that changed under it is refused). They pin that an
//! undo landing before the save is never overtaken by the change it undid,
//! that a new folder can be named where it landed, that an emptied file keeps
//! its last good save point and gains no fragment, that no mix of edits,
//! undo, redo and hand edits ever leaves a record pointing at a missing parent,
//! and that a new label's resize and its Full width each undo as one step.

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant, SystemTime};

    use crate::config::config_file::LauncherEntry;
    use crate::config::scratch::ScratchDirectory;
    use crate::config::settings::{
        BackupPin, DiskChange, EditRefused, History, SaveOutcome, SaveSnapshot, SettingsPaths,
        SettingsSession, SettingsStore, Step, StepDirection, plan_step, save_snapshot,
    };
    use crate::config::start::{
        CellPlacement, EditLabel, Footprint, IdSource, ItemAddress, LayoutEdit, PageAddress, StartItem,
        StartLayout, TileSize, TileTarget, arrange, on_grid, resolve_start_layout,
    };

    struct Counter(u64);

    impl IdSource for Counter {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    const LAYOUT: &str = "; my start\r\n[look]\r\nform = docked\r\n\r\n\
        [page.p1]\r\norder = 1\r\nname = Work\r\n\r\n\
        [tile.mail]\r\nparent = page.p1\r\norder = 1\r\nsize = medium\r\ntarget = app:Mail!App\r\nlabel = Mail\r\n\r\n\
        [folder.f1]\r\nparent = page.p1\r\norder = 2\r\nsize = medium\r\nname = Media\r\n\r\n\
        [tile.m1]\r\nparent = folder.f1\r\norder = 1\r\nsize = medium\r\ntarget = app:M1!App\r\n\r\n\
        [tile.m2]\r\nparent = folder.f1\r\norder = 2\r\nsize = medium\r\ntarget = app:M2!App\r\n\r\n\
        [tile.m3]\r\nparent = folder.f1\r\norder = 3\r\nsize = medium\r\ntarget = app:M3!App\r\n\r\n\
        [tile.notes]\r\nparent = page.p1\r\norder = 3\r\nsize = wide\r\ntarget = app:Notes!App\r\n\r\n\
        [page.p2]\r\norder = 2\r\n\r\n\
        [tile.files]\r\nparent = page.p2\r\norder = 1\r\nsize = large\r\ntarget = path:C:\\Files\r\n\r\n\
        [tile.calc]\r\nparent = page.p2\r\norder = 2\r\nsize = small\r\ntarget = app:Calc!App\r\n";

    fn session(text: &str) -> SettingsSession {
        let store = SettingsStore::from_bytes(Some(text.as_bytes()), &mut Vec::new())
            .expect("the text decodes");
        SettingsSession::new(store, Some(text.as_bytes().to_vec()), true)
    }

    fn launchers() -> Vec<LauncherEntry> {
        vec![LauncherEntry {
            section_name: "launcher.Term".to_owned(),
            label: "Term".to_owned(),
            target: "x.exe".to_owned(),
        }]
    }

    fn layout(session: &SettingsSession, launchers: &[LauncherEntry]) -> StartLayout {
        resolve_start_layout(session.store().start(), launchers)
    }

    /// Every tile's target, sorted.
    fn targets(layout: &StartLayout) -> Vec<String> {
        let mut found: Vec<String> = layout.tiles().map(|tile| format!("{:?}", tile.target)).collect();
        found.sort();
        found
    }

    /// Commit a layout edit the way the application does: the snapshot it
    /// hands the writer, if any.
    fn commit_edit(
        session: &mut SettingsSession,
        history: &mut History<EditLabel>,
        launchers: &[LauncherEntry],
        edit: &LayoutEdit,
        ids: &mut Counter,
    ) -> Option<SaveSnapshot> {
        let held = history.held_ids();
        let arrangement = arrange(
            session.store().start(),
            launchers,
            edit,
            ids,
            &held,
            &|_| None,
        )
        .ok()?;
        let mut committed = session
            .commit_operations(&arrangement.operations, arrangement.pin)
            .ok()?;
        let changes = std::mem::take(&mut committed.changes);
        if !changes.is_empty() {
            history.record(Step {
                label: arrangement.label,
                changes,
            });
        }
        committed.snapshot
    }

    /// Walk the history one step back or forward: the snapshot handed over.
    fn walk(
        session: &mut SettingsSession,
        history: &mut History<EditLabel>,
        direction: StepDirection,
    ) -> Option<SaveSnapshot> {
        let step = match direction {
            StepDirection::Undo => history.take_undo(),
            StepDirection::Redo => history.take_redo(),
        }?;
        let plan = plan_step(&step, session.store(), direction);
        match direction {
            StepDirection::Undo => history.undone(step),
            StepDirection::Redo => history.redone(step),
        }
        if plan.operations.is_empty() {
            return None;
        }
        session
            .commit_operations(&plan.operations, None)
            .ok()
            .and_then(|committed| committed.snapshot)
    }

    /// The settings writer: it holds the newest snapshot it was handed and,
    /// when its debounce ends, saves that one against the file on disk.
    struct Writer {
        held: Option<SaveSnapshot>,
        disk: Vec<u8>,
    }

    impl Writer {
        fn new(text: &str) -> Writer {
            Writer {
                held: None,
                disk: text.as_bytes().to_vec(),
            }
        }

        fn hand(&mut self, snapshot: Option<SaveSnapshot>) {
            if snapshot.is_some() {
                self.held = snapshot;
            }
        }

        /// The debounce ends: save the held snapshot, or find the file changed
        /// and report it.
        fn fire(&mut self, session: &mut SettingsSession) {
            let Some(snapshot) = self.held.take() else {
                return;
            };
            if snapshot.baseline.as_deref() != Some(self.disk.as_slice()) {
                let change = session.changed_on_disk(Some(self.disk.clone()), &mut Vec::new());
                if let DiskChange::Reloaded { committed, .. } = change {
                    self.hand(committed.snapshot);
                }
                return;
            }
            self.disk = snapshot.bytes.clone();
            session.saved(snapshot.revision, snapshot.bytes.clone());
            session.changed_on_disk(Some(snapshot.bytes), &mut Vec::new());
        }

        /// A hand edit lands on disk and the watcher reports it.
        fn hand_edit(&mut self, session: &mut SettingsSession, edited: Vec<u8>) {
            self.disk = edited;
            let change = session.changed_on_disk(Some(self.disk.clone()), &mut Vec::new());
            if let DiskChange::Reloaded { committed, .. } = change {
                self.hand(committed.snapshot);
            }
        }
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

    // ############################
    // # Undo inside the debounce #
    // ############################

    #[test]
    fn an_undo_inside_the_debounce_is_not_overtaken_by_the_held_save() {
        let mut session = session(LAYOUT);
        let mut history = History::new();
        let mut writer = Writer::new(LAYOUT);
        let mail = address(&layout(&session, &[]), 0, 0);
        let edit = LayoutEdit::Place {
            item: mail,
            page: 0,
            cell: Some((6, 2)),
        };
        writer.hand(commit_edit(
            &mut session,
            &mut history,
            &[],
            &edit,
            &mut Counter(0),
        ));
        let undone = walk(&mut session, &mut history, StepDirection::Undo);
        assert!(undone.is_some(), "the undo supersedes the held move");
        writer.hand(undone);
        let shown = format!("{:?}", layout(&session, &[]).pages);
        writer.fire(&mut session);
        assert_eq!(writer.disk, LAYOUT.as_bytes(), "the file stays as it was");
        assert_eq!(format!("{:?}", layout(&session, &[]).pages), shown);
    }

    #[test]
    fn a_drop_that_pushes_is_one_step_and_undo_puts_every_tile_back() {
        let mut session = session(LAYOUT);
        let mut history = History::new();
        let before = layout(&session, &[]);
        let edit = LayoutEdit::Place {
            item: address(&before, 0, 0),
            page: 0,
            cell: Some((2, 0)),
        };
        commit_edit(&mut session, &mut history, &[], &edit, &mut Counter(0))
            .expect("the drop is handed over");
        assert_ne!(layout(&session, &[]), before);
        walk(&mut session, &mut history, StepDirection::Undo).expect("one undo");
        assert_eq!(layout(&session, &[]), before, "cells included");
        assert!(!history.can_undo(), "the drop was one step");
        walk(&mut session, &mut history, StepDirection::Redo).expect("one redo");
        assert_ne!(layout(&session, &[]), before);
    }

    #[test]
    fn a_pin_undone_inside_the_debounce_leaves_the_file_as_it_was() {
        let text = "; mine\r\n[look]\r\nform = docked\r\n";
        let mut session = session(text);
        let mut history = History::new();
        let mut writer = Writer::new(text);
        let pin = LayoutEdit::Pin {
            target: TileTarget::App("Calc!App".to_owned()),
            target_path: None,
            label: "Calculator".to_owned(),
            page: 0,
            cell: None,
        };
        writer.hand(commit_edit(
            &mut session,
            &mut history,
            &[],
            &pin,
            &mut Counter(0),
        ));
        writer.hand(walk(&mut session, &mut history, StepDirection::Undo));
        writer.fire(&mut session);
        assert_eq!(writer.disk, text.as_bytes());
        assert_eq!(
            session.store().line_texts(),
            ["; mine", "[look]", "form = docked"]
        );
    }

    #[test]
    fn a_superseded_save_that_lands_late_is_taken_as_hexways_own() {
        let mut session = session(LAYOUT);
        let mut history = History::new();
        let mail = address(&layout(&session, &[]), 0, 0);
        let edit = LayoutEdit::Place {
            item: mail,
            page: 1,
            cell: Some((0, 0)),
        };
        let moved = commit_edit(&mut session, &mut history, &[], &edit, &mut Counter(0))
            .expect("the move is handed over");
        let undone =
            walk(&mut session, &mut history, StepDirection::Undo).expect("the undo is handed over");
        let shown = targets(&layout(&session, &[]));
        let pages = format!("{:?}", layout(&session, &[]).pages);
        // The writer was already writing the move when the undo came.
        assert!(matches!(
            session.changed_on_disk(Some(moved.bytes), &mut Vec::new()),
            DiskChange::OwnWrite
        ));
        assert_eq!(format!("{:?}", layout(&session, &[]).pages), pages);
        session.saved(undone.revision, undone.bytes.clone());
        assert!(!matches!(
            session.changed_on_disk(Some(undone.bytes), &mut Vec::new()),
            DiskChange::Reloaded { .. }
        ));
        assert_eq!(targets(&layout(&session, &[])), shown);
        assert_eq!(format!("{:?}", layout(&session, &[]).pages), pages);
    }

    #[test]
    fn a_save_of_what_the_file_already_holds_writes_nothing() {
        let scratch = ScratchDirectory::new("identical_save");
        let paths = SettingsPaths {
            settings_file: scratch.path.join("settings.ini"),
            backup_directory: Some(scratch.path.join("backups")),
        };
        std::fs::write(&paths.settings_file, LAYOUT).unwrap();
        let snapshot = SaveSnapshot {
            revision: 3,
            bytes: LAYOUT.as_bytes().to_vec(),
            lines: Vec::new(),
            baseline: Some(LAYOUT.as_bytes().to_vec()),
            pins: vec![BackupPin::BeforeReset],
        };
        let outcome = save_snapshot(&paths, &snapshot, SystemTime::now(), true);
        assert!(matches!(outcome, SaveOutcome::Saved { revision: 3, .. }));
        assert!(!scratch.path.join("backups").exists(), "no save point");
    }

    // ##########################################
    // # Fuzz: edits, undo, redo and hand edits #
    // ##########################################

    fn random(seed: u32) -> impl FnMut(usize) -> usize {
        let mut seed = seed;
        move |bound: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % bound.max(1)
        }
    }

    fn any_address(
        layout: &StartLayout,
        next: &mut impl FnMut(usize) -> usize,
    ) -> Option<ItemAddress> {
        let page = next(layout.pages.len());
        let items = &layout.pages[page].items;
        if items.is_empty() {
            return None;
        }
        let index = next(items.len());
        match &items[index] {
            StartItem::Folder { tiles, .. } if next(2) == 0 && !tiles.is_empty() => {
                let inner = next(tiles.len());
                Some(ItemAddress {
                    page,
                    index,
                    tab: None,
                    folder_index: Some(inner),
                    record: tiles[inner].record.clone(),
                })
            }
            item => Some(ItemAddress {
                page,
                index,
                tab: None,
                folder_index: None,
                record: item.record().map(str::to_owned),
            }),
        }
    }

    /// A random edit; `unpins` adds removals, page deletes and pins.
    fn any_edit(
        layout: &StartLayout,
        next: &mut impl FnMut(usize) -> usize,
        unpins: bool,
    ) -> Option<LayoutEdit> {
        let item = any_address(layout, next)?;
        let other = any_address(layout, next)?;
        let kinds = if unpins { 10 } else { 7 };
        Some(match next(kinds) {
            0 => LayoutEdit::Place {
                item,
                page: next(layout.pages.len() + 1),
                cell: [None, Some((next(12) as u32, next(8) as u32))][next(2)],
            },
            1 => LayoutEdit::MakeFolder {
                target: other,
                dragged: item,
            },
            2 => LayoutEdit::MoveIntoFolder {
                item,
                folder: other,
                index: (next(2) == 1).then(|| next(4)),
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
            6 => LayoutEdit::MovePage {
                from: PageAddress {
                    index: item.page,
                    record: layout.pages[item.page].record.clone(),
                },
                to: next(layout.pages.len()),
            },
            7 => LayoutEdit::Remove { item },
            8 => {
                let page = next(layout.pages.len());
                LayoutEdit::DeletePage {
                    page: PageAddress {
                        index: page,
                        record: layout.pages[page].record.clone(),
                    },
                }
            }
            _ => LayoutEdit::Pin {
                target: TileTarget::App(format!("Pinned{}!App", next(1000))),
                target_path: None,
                label: "Pinned".to_owned(),
                page: next(layout.pages.len()),
                cell: None,
            },
        })
    }

    fn hand_edited(bytes: &[u8], kind: usize, round: usize) -> Vec<u8> {
        let text = String::from_utf8(bytes.to_vec()).expect("the file is text");
        match kind {
            0 => format!("; hand comment {round}\r\n{text}"),
            1 => text.replacen("label = Mail", "label = Mail by hand", 1),
            2 => text.replacen("name = Work", "name = Work by hand", 1),
            _ => format!("{text}\r\n[hidden_app.h{round}]\r\ntarget = app:Hide{round}!App\r\n"),
        }
        .into_bytes()
    }

    /// Every `parent` names a record the file holds.
    fn assert_no_orphans(session: &SettingsSession, round: usize, log: &[String]) {
        let lines = session.store().line_texts();
        let mut names: Vec<String> = Vec::new();
        let mut parents: Vec<(String, String)> = Vec::new();
        let mut current = String::new();
        for line in &lines {
            let line = line.trim();
            if let Some(name) = line
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
            {
                current = name.to_ascii_lowercase();
                names.push(current.clone());
            } else if let Some(parent) = line.strip_prefix("parent = ") {
                parents.push((current.clone(), parent.to_ascii_lowercase()));
            }
        }
        for (record, parent) in parents {
            assert!(
                names.contains(&parent),
                "round {round}: {record} points at missing {parent}\n{log:#?}\n{}",
                lines.join("\n")
            );
        }
    }

    /// The layout with twenty-two more tiles of mixed sizes, so pages fill
    /// and pushes and spills happen.
    fn dense() -> String {
        let mut text = LAYOUT.to_owned();
        let sizes = ["medium", "small", "wide", "medium"];
        for index in 0..22 {
            let (page, order) = match index {
                0..16 => (if index < 8 { "p1" } else { "p2" }, index + 4),
                _ => ("p2", index - 13),
            };
            text.push_str(&format!(
                "[tile.x{index}]\r\nparent = page.{page}\r\norder = {order}\r\nsize = {}\r\n\
                 target = app:X{index}!App\r\n",
                sizes[index % 4]
            ));
        }
        text
    }

    /// Every item's record and cell, page by page.
    fn cells(layout: &StartLayout) -> Vec<Vec<(Option<String>, CellPlacement)>> {
        layout
            .pages
            .iter()
            .map(|page| {
                let records = page.items.iter().map(|item| item.record().map(str::to_owned));
                records.zip(page.cells.iter().copied()).collect()
            })
            .collect()
    }

    /// Read back as written, the file draws no clash report, and every
    /// tile sits on the grid, overlapping none.
    fn assert_settled(
        session: &SettingsSession,
        launchers: &[LauncherEntry],
        round: usize,
        log: &[String],
    ) {
        let text = session.store().line_texts().join("\n");
        let mut diagnostics = Vec::new();
        let reread =
            SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics).expect("decodes");
        let clashes: Vec<String> = diagnostics
            .iter()
            .map(|diagnostic| format!("{:?}", diagnostic.kind))
            .filter(|kind| kind.contains("CellMoved") || kind.contains("NoRoom"))
            .collect();
        assert!(clashes.is_empty(), "round {round}: {clashes:?}\n{log:#?}\n{text}");
        for page in &resolve_start_layout(reread.start(), launchers).pages {
            for (first, cell) in page.cells.iter().enumerate() {
                assert!(on_grid(*cell), "round {round}: {cell:?}\n{log:#?}\n{text}");
                for other in &page.cells[first + 1..] {
                    let apart = cell.column + cell.columns <= other.column
                        || other.column + other.columns <= cell.column
                        || cell.row + cell.rows <= other.row
                        || other.row + other.rows <= cell.row;
                    assert!(apart, "round {round}: {cell:?} {other:?}\n{log:#?}\n{text}");
                }
            }
        }
    }

    /// Mix edits, undo, redo, the writer's saves and hand edits on `text`;
    /// every tile stays (unless `unpins`), settled on the grid, nothing is
    /// orphaned, and undoing everything shows the tiles as they began, each
    /// where it was.
    fn fuzz(text: &str, rounds: usize, unpins: bool) {
        let mut next = random(0xA5A5_1234);
        let launchers = launchers();
        for round in 0..rounds {
            let mut session = session(text);
            let mut history = History::new();
            let mut ids = Counter(round as u64 * 10_000);
            let mut writer = Writer::new(text);
            let expected = targets(&layout(&session, &launchers));
            let expected_cells = cells(&layout(&session, &launchers));
            let mut log: Vec<String> = Vec::new();
            for _ in 0..40 {
                let shown = layout(&session, &launchers);
                match next(12) {
                    0..=5 => {
                        let Some(edit) = any_edit(&shown, &mut next, unpins) else {
                            continue;
                        };
                        log.push(format!("{edit:?}"));
                        let handed =
                            commit_edit(&mut session, &mut history, &launchers, &edit, &mut ids);
                        writer.hand(handed);
                    }
                    6 | 7 => {
                        log.push("undo".to_owned());
                        writer.hand(walk(&mut session, &mut history, StepDirection::Undo));
                    }
                    8 => {
                        log.push("redo".to_owned());
                        writer.hand(walk(&mut session, &mut history, StepDirection::Redo));
                    }
                    9 | 10 => {
                        log.push("save".to_owned());
                        writer.fire(&mut session);
                    }
                    _ => {
                        let kind = next(4);
                        log.push(format!("hand edit {kind}"));
                        let edited = hand_edited(&writer.disk, kind, round);
                        writer.hand_edit(&mut session, edited);
                    }
                }
                assert_no_orphans(&session, round, &log);
                assert_settled(&session, &launchers, round, &log);
                if !unpins {
                    let now = targets(&layout(&session, &launchers));
                    assert_eq!(now, expected, "round {round}: {log:#?}");
                }
            }
            writer.fire(&mut session);
            while history.can_undo() {
                writer.hand(walk(&mut session, &mut history, StepDirection::Undo));
            }
            writer.fire(&mut session);
            let restored = targets(&layout(&session, &launchers));
            assert_eq!(
                restored, expected,
                "round {round} after undoing all: {log:#?}"
            );
            let restored = cells(&layout(&session, &launchers));
            assert_eq!(
                restored, expected_cells,
                "round {round} after undoing all: {log:#?}"
            );
            assert_no_orphans(&session, round, &log);
        }
    }

    #[test]
    fn moves_folders_resizes_undo_redo_saves_and_hand_edits_keep_every_tile() {
        fuzz(LAYOUT, 300, false);
    }

    #[test]
    fn on_crowded_pages_every_edit_settles_on_the_grid_and_undo_puts_each_tile_back() {
        fuzz(&dense(), 50, false);
        fuzz(&dense(), 50, true);
    }

    #[test]
    fn with_unpins_pins_and_page_deletes_nothing_is_orphaned_and_undo_restores_all() {
        fuzz(LAYOUT, 400, true);
    }

    // ###############
    // # Cost, scale #
    // ###############

    /// A layout of `pages` pages of twelve tiles each.
    fn large_layout(pages: usize) -> String {
        let mut text = String::from("[look]\r\nform = docked\r\n");
        for page in 0..pages {
            text.push_str(&format!("\r\n[page.p{page}]\r\norder = {}\r\n", page + 1));
            for tile in 0..12 {
                text.push_str(&format!(
                    "\r\n[tile.t{page}x{tile}]\r\nparent = page.p{page}\r\norder = {}\r\n\
                     size = medium\r\ntarget = app:A{page}x{tile}!App\r\nlabel = App {page} {tile}\r\n",
                    tile + 1
                ));
            }
        }
        text
    }

    /// A layout under test: its session and history, its text, and how many
    /// tiles it shows.
    struct Timed {
        session: SettingsSession,
        history: History<EditLabel>,
        text: String,
        tiles: usize,
    }

    impl Timed {
        fn new(pages: usize) -> Timed {
            let text = large_layout(pages);
            Timed {
                session: session(&text),
                history: History::new(),
                text,
                tiles: pages * 12,
            }
        }

        /// One reset, and how long its undo takes; the undo brings back every
        /// tile and the very bytes.
        fn undo_of_a_reset(&mut self) -> Duration {
            commit_edit(
                &mut self.session,
                &mut self.history,
                &[],
                &LayoutEdit::Reset,
                &mut Counter(0),
            )
            .expect("the reset is saved");
            let started = Instant::now();
            walk(&mut self.session, &mut self.history, StepDirection::Undo).expect("the undo is saved");
            let took = started.elapsed();
            let shown = layout(&self.session, &[]);
            let count: usize = shown.pages.iter().map(|page| page.items.len()).sum();
            assert_eq!(count, self.tiles);
            assert_eq!(self.session.store().serialise(), self.text.as_bytes());
            took
        }
    }

    #[test]
    fn undoing_a_reset_grows_with_the_layout_and_no_faster() {
        let (mut small, mut large) = (Timed::new(10), Timed::new(40));
        // Taken in turn, the best of five each, so a busy moment weighs on
        // both sizes alike and one slow run counts against neither.
        let (mut fastest_small, mut fastest_large) = (Duration::MAX, Duration::MAX);
        for _ in 0..5 {
            fastest_small = fastest_small.min(small.undo_of_a_reset());
            fastest_large = fastest_large.min(large.undo_of_a_reset());
        }
        // Four times the tiles: a cost growing with the layout stays near
        // four times, one growing with its square reaches sixteen.
        let ratio = fastest_large.as_secs_f64() / fastest_small.as_secs_f64().max(0.000_5);
        assert!(ratio < 10.0, "120 tiles {fastest_small:?}, 480 tiles {fastest_large:?}");
        #[cfg(not(debug_assertions))]
        assert!(fastest_large < Duration::from_millis(100), "the undo took {fastest_large:?}");
    }

    // ##########
    // # Naming #
    // ##########

    #[test]
    fn a_new_folder_can_be_named_where_it_landed() {
        let mut session = session(LAYOUT);
        let mut ids = Counter(0);
        let shown = layout(&session, &[]);
        let edit = LayoutEdit::MakeFolder {
            target: address(&shown, 0, 2),
            dragged: address(&shown, 0, 0),
        };
        let arrangement = arrange(session.store().start(), &[], &edit, &mut ids, &[], &|_| {
            None
        })
        .expect("the folder is made");
        let made = arrangement.to_name.clone().expect("a folder was made");
        assert!(
            made.record.is_some(),
            "the new folder is named by its record"
        );
        session
            .commit_operations(&arrangement.operations, None)
            .unwrap();
        let rename = LayoutEdit::RenameItem {
            item: made,
            name: "Box".to_owned(),
        };
        let renamed = arrange(
            session.store().start(),
            &[],
            &rename,
            &mut ids,
            &[],
            &|_| None,
        )
        .expect("naming the new folder");
        session
            .commit_operations(&renamed.operations, None)
            .unwrap();
        let shown = layout(&session, &[]);
        assert!(
            shown.pages[0]
                .items
                .iter()
                .any(|item| matches!(item, StartItem::Folder { name, .. } if name == "Box"))
        );
    }

    #[test]
    fn a_folder_made_from_the_seed_tile_and_a_stored_one_is_named_by_its_new_record() {
        let mut session = session("[look]\r\nform = docked\r\n");
        let mut ids = Counter(0);
        // Pinning beside the seed writes the seed's tile with it.
        let pin = LayoutEdit::Pin {
            target: TileTarget::App("Mail!App".to_owned()),
            target_path: None,
            label: "Mail".to_owned(),
            page: 0,
            cell: None,
        };
        let pinned = arrange(session.store().start(), &[], &pin, &mut ids, &[], &|_| None).expect("pinned");
        session.commit_operations(&pinned.operations, None).unwrap();
        let shown = layout(&session, &[]);
        let at = |name: &str| {
            let items = &shown.pages[0].items;
            let index = items
                .iter()
                .position(|item| matches!(item, StartItem::Tile(tile) if tile.test_name() == name))
                .unwrap_or_else(|| panic!("{name} shows"));
            ItemAddress { page: 0, index, tab: None, folder_index: None, record: items[index].record().map(str::to_owned) }
        };
        let edit = LayoutEdit::MakeFolder { target: at("Mail"), dragged: at("Hexway settings") };
        let arrangement = arrange(session.store().start(), &[], &edit, &mut ids, &[], &|_| None).expect("the folder is made");
        session.commit_operations(&arrangement.operations, None).unwrap();
        let made = arrangement.to_name.expect("a folder was made");
        assert!(made.record.is_some(), "named by its new record");
        let rename = LayoutEdit::RenameItem { item: made, name: "Box".to_owned() };
        assert!(arrange(session.store().start(), &[], &rename, &mut ids, &[], &|_| None).is_ok());
    }

    #[test]
    fn a_rename_of_a_seed_tile_writes_a_clean_label_and_its_undo_leaves_no_record() {
        let mut session = session("[look]\r\nform = docked\r\n");
        let mut history = History::new();
        let item = ItemAddress {
            page: 0,
            index: 0,
            tab: None,
            folder_index: None,
            record: None,
        };
        let rename = LayoutEdit::RenameItem {
            item,
            name: "  Mine  ".to_owned(),
        };
        let snapshot = commit_edit(&mut session, &mut history, &[], &rename, &mut Counter(0))
            .expect("the rename is saved");
        assert!(snapshot.lines.contains(&"label = Mine".to_owned()));
        walk(&mut session, &mut history, StepDirection::Undo);
        assert_eq!(session.store().line_texts(), ["[look]", "form = docked"]);
    }

    // ########
    // # Pins #
    // ########

    #[test]
    fn a_reset_coalesced_with_a_later_edit_still_pins_the_layout_before_the_reset() {
        let scratch = ScratchDirectory::new("reset_pin_coalesced");
        let paths = SettingsPaths {
            settings_file: scratch.path.join("settings.ini"),
            backup_directory: Some(scratch.path.join("backups")),
        };
        std::fs::write(&paths.settings_file, LAYOUT).unwrap();
        let mut session = session(LAYOUT);
        let mut ids = Counter(0);
        let reset = arrange(
            session.store().start(),
            &[],
            &LayoutEdit::Reset,
            &mut ids,
            &[],
            &|_| None,
        )
        .unwrap();
        session
            .commit_operations(&reset.operations, reset.pin)
            .unwrap();
        let rename = LayoutEdit::RenameItem {
            item: ItemAddress {
                page: 0,
                index: 0,
                tab: None,
                folder_index: None,
                record: None,
            },
            name: "Mine".to_owned(),
        };
        let renamed = arrange(
            session.store().start(),
            &[],
            &rename,
            &mut ids,
            &[],
            &|_| None,
        )
        .unwrap();
        let newest = session
            .commit_operations(&renamed.operations, None)
            .unwrap()
            .snapshot
            .expect("the newest snapshot");
        let outcome = save_snapshot(&paths, &newest, SystemTime::now(), true);
        assert!(matches!(outcome, SaveOutcome::Saved { .. }), "{outcome:?}");
        let mut kept: Vec<(String, Vec<u8>)> = std::fs::read_dir(scratch.path.join("backups"))
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                let name = entry.file_name().to_string_lossy().into_owned();
                (name, std::fs::read(entry.path()).unwrap())
            })
            .collect();
        kept.sort();
        let before_reset = kept
            .iter()
            .find(|(name, _)| name.ends_with("-before-reset.ini"))
            .expect("a copy before the reset");
        assert_eq!(before_reset.1, LAYOUT.as_bytes());
        assert!(
            kept.iter()
                .any(|(name, _)| name.ends_with("-large-delete.ini"))
        );
    }

    #[test]
    fn a_file_emptied_under_an_unsaved_edit_keeps_what_hexway_last_held_and_gains_no_fragment() {
        let mut session = session(LAYOUT);
        let mut history = History::new();
        let mail = address(&layout(&session, &[]), 0, 0);
        let edit = LayoutEdit::Place {
            item: mail,
            page: 5,
            cell: None,
        };
        commit_edit(&mut session, &mut history, &[], &edit, &mut Counter(0))
            .expect("the move is handed over");
        let change = session.changed_on_disk(Some(Vec::new()), &mut Vec::new());
        let DiskChange::Reloaded {
            committed,
            dropped_edits,
            kept_content,
            emptied,
        } = change
        else {
            panic!("the emptied file reloads");
        };
        assert!(emptied);
        let kept = kept_content.expect("what Hexway last held is kept");
        assert_eq!(
            kept.bytes,
            LAYOUT.as_bytes(),
            "the last bytes loaded, not a rolling copy"
        );
        assert_eq!(kept.pin, BackupPin::BeforeEmpty);
        assert!(committed.snapshot.is_none(), "nothing is written over it");
        assert!(!dropped_edits.is_empty());
        assert!(
            dropped_edits
                .iter()
                .all(|(_, refused)| *refused == EditRefused::FileEmptied)
        );
        assert!(session.store().line_texts().is_empty());
    }

    #[test]
    fn undo_after_the_file_is_emptied_writes_no_orphan() {
        let mut session = session(LAYOUT);
        let mut history = History::new();
        let mut writer = Writer::new(LAYOUT);
        let mail = address(&layout(&session, &[]), 0, 0);
        let remove = LayoutEdit::Remove { item: mail };
        writer.hand(commit_edit(
            &mut session,
            &mut history,
            &[],
            &remove,
            &mut Counter(0),
        ));
        writer.fire(&mut session);
        // A tool empties the file; the watch reports it. The history still
        // holds the removal (the application clears it; this walks it anyway).
        writer.hand_edit(&mut session, Vec::new());
        let undone = walk(&mut session, &mut history, StepDirection::Undo);
        assert!(
            undone.is_none(),
            "the tile's page is gone: nothing comes back"
        );
        assert!(session.store().line_texts().is_empty());
        let shown = layout(&session, &[]);
        assert!(!shown.pages[0].items.is_empty(), "the default layout shows");
    }

    #[test]
    fn a_page_and_its_tiles_come_back_together() {
        let mut session = session(LAYOUT);
        let mut history = History::new();
        let shown = layout(&session, &[]);
        let delete = LayoutEdit::DeletePage {
            page: PageAddress {
                index: 1,
                record: shown.pages[1].record.clone(),
            },
        };
        commit_edit(&mut session, &mut history, &[], &delete, &mut Counter(0))
            .expect("the page goes");
        walk(&mut session, &mut history, StepDirection::Undo);
        assert_eq!(targets(&layout(&session, &[])), targets(&shown));
    }

    // ##########
    // # Labels #
    // ##########

    #[test]
    fn a_new_labels_resize_and_its_full_width_each_undo_as_one_step() {
        let text = "[page.p1]\r\norder = 1\r\n\
            [tile.a]\r\nparent = page.p1\r\norder = 1\r\ncol = 0\r\nrow = 0\r\nsize = medium\r\ntarget = app:A!App\r\n";
        let mut session = session(text);
        let mut history = History::new();
        let mut ids = Counter(0);
        let add = LayoutEdit::AddLabel { page: 0, cell: None, text: "Label".to_owned() };
        commit_edit(&mut session, &mut history, &[], &add, &mut ids);
        let label = |session: &SettingsSession| {
            let shown = layout(session, &[]);
            let at = shown.pages[0].items.iter().position(|item| matches!(item, StartItem::Label(_))).expect("a label");
            (address(&shown, 0, at), shown.pages[0].cells[at])
        };
        let cell = |column, row, columns, rows| CellPlacement { column, row, columns, rows };
        assert_eq!(label(&session).1, cell(2, 0, 4, 1));
        let resize = LayoutEdit::Resize { item: label(&session).0, size: Footprint::new(6, 2) };
        commit_edit(&mut session, &mut history, &[], &resize, &mut ids);
        assert_eq!(label(&session).1, cell(2, 0, 6, 2));
        let wide = LayoutEdit::FullWidth { item: label(&session).0 };
        commit_edit(&mut session, &mut history, &[], &wide, &mut ids);
        assert_eq!(label(&session).1, cell(0, 0, 12, 2));
        walk(&mut session, &mut history, StepDirection::Undo);
        assert_eq!(label(&session).1, cell(2, 0, 6, 2), "Undo takes Full width back");
        walk(&mut session, &mut history, StepDirection::Undo);
        assert_eq!(label(&session).1, cell(2, 0, 4, 1), "and then the resize");
    }
}
