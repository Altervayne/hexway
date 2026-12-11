//! Arranging around the edges: an app tile whose app is gone opens the
//! program it was pinned from, a routine or a command in a folder runs as it
//! does on the page, the footer's chip after an undo offers Redo,
//! Retry after a failed save, no "Run as administrator" for a packaged app,
//! All apps taking the grid column, the "..." menu's Lock Start layout,
//! a routine's or quick command's own rows, the name its tile keeps, and
//! "Open group" opening its panel in edit mode, editable there.

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use crate::config::{StartItem, StartTile, TileSize, TileTarget};
    use crate::locale::Catalog;
    use crate::ui::start::apps::{AppList, StartApp};
    use crate::ui::start::commands::{CommandContent, CommandKind, StartCommand};
    use crate::ui::start::drag::drag_harness::{Harness, page_of};
    use crate::ui::start::edit::Landing;
    use crate::ui::start::geometry::{HEADER_HEIGHT, HEADER_TOP};
    use crate::ui::start::start_tests::{opened, press};
    use crate::ui::start::tiles::tile_problem;
    use crate::ui::start::{StartAction, StartKey, StartRun, Target, TileStatus};

    fn app(name: &str, parsing_name: &str) -> StartApp {
        StartApp {
            name: name.to_owned(),
            parsing_name: parsing_name.to_owned(),
            link_target: None,
            module: None,
            is_new: false,
            jump_id: parsing_name.to_owned(),
        }
    }

    /// What activating `tile` does with `apps` installed.
    fn activate(tile: &StartTile, apps: &AppList) -> StartAction {
        let mut start = opened(Vec::new());
        start.apps = apps.clone();
        start.activate_tile(tile).action
    }

    fn tile(target_path: Option<&str>) -> StartTile {
        StartTile {
            size: TileSize::Medium,
            label: "Tool".to_owned(),
            target: Some(TileTarget::App("Vendor.Tool".to_owned())),
            locked: false,
            record: Some("tile.t".to_owned()),
            label_from_app: false,
            default_name: None,
            target_path: target_path.map(str::to_owned),
            appearance: Default::default(),
        }
    }

    #[test]
    fn an_app_that_is_gone_opens_the_program_it_was_pinned_from() {
        let gone = AppList {
            apps: vec![app("Other", "Other.App")],
            known: true,
            identities: Vec::new(),
        };
        let pinned = tile(Some(r"C:\Tools\tool.exe"));
        assert_eq!(tile_problem(&pinned, &[], &gone), None);
        let fallback = StartAction::Run(StartRun::Open {
            target: TileTarget::Path(r"C:\Tools\tool.exe".to_owned()),
            label: "Tool".to_owned(),
            record: pinned.record.clone(),
        });
        assert_eq!(activate(&pinned, &gone), fallback);
        // Shown as the app now listed for its program, it still opens its
        // program until the person updates it.
        let rematched = AppList {
            apps: vec![app("Tool", "Vendor.Tool.2")],
            identities: vec![crate::ui::start::apps::TileIdentity {
                parsing_name: "Vendor.Tool".to_owned(),
                target_path: Some(r"C:\Tools\tool.exe".to_owned()),
                name: Some("Tool".to_owned()),
                icon: crate::ui::start::IconOf::App("Vendor.Tool.2".to_owned()),
                app: Some("Vendor.Tool.2".to_owned()),
                update_to: Some("Vendor.Tool.2".to_owned()),
            }],
            ..gone.clone()
        };
        assert_eq!(activate(&pinned, &rematched), fallback, "activation is unchanged");
        let missing = [(r"C:\Tools\tool.exe".to_owned(), TileStatus::Missing)];
        assert_eq!(
            tile_problem(&pinned, &missing, &gone).map(|key| Catalog::english().text(key)),
            Some("Not installed")
        );
        let bare = tile(None);
        let problem = tile_problem(&bare, &[], &gone).map(|key| Catalog::english().text(key));
        assert_eq!(problem, Some("Not installed"));
        assert_eq!(activate(&bare, &gone), StartAction::None);
        let installed = AppList {
            apps: vec![app("Tool", "vendor.tool")],
            known: true,
            identities: Vec::new(),
        };
        assert!(matches!(
            activate(&pinned, &installed),
            StartAction::Run(StartRun::Open {
                target: TileTarget::App(_),
                ..
            })
        ));
    }

    #[test]
    fn a_refusal_in_the_footer_offers_no_undo() {
        let mut harness = Harness::new(&page_of(3), false);
        let layout = harness.start.layout.clone();
        let landing = Landing {
            announcement: Some("The last page cannot be deleted.".to_owned()),
            refusal: true,
            ..Landing::default()
        };
        harness.start.set_layout(layout, landing, Instant::now());
        let footer = harness.start.arrange.footer.as_ref().expect("said");
        assert!(!footer.offers_step);
    }

    #[test]
    fn after_an_undo_the_footer_chip_offers_redo() {
        let mut harness = Harness::new(&page_of(3), false);
        let layout = harness.start.layout.clone();
        let landing = Landing {
            announcement: Some("Undo: move T0.".to_owned()),
            offers_redo: true,
            ..Landing::default()
        };
        harness
            .start
            .set_layout(layout.clone(), landing, Instant::now());
        let outcome = harness
            .start
            .activate_arrange_target(Target::FooterChip, Instant::now());
        assert_eq!(outcome.action, StartAction::Redo);
        harness.start.set_layout(
            layout,
            Landing {
                announcement: Some("Moved T0.".to_owned()),
                ..Landing::default()
            },
            Instant::now(),
        );
        let outcome = harness
            .start
            .activate_arrange_target(Target::FooterChip, Instant::now());
        assert_eq!(outcome.action, StartAction::Undo);
    }

    #[test]
    fn retry_after_a_failed_save_asks_for_the_save_again() {
        let mut harness = Harness::new(&page_of(3), true);
        harness.start.note_saved(false, Instant::now());
        assert!(harness.start.arrange.save_failed);
        let outcome = harness
            .start
            .activate_arrange_target(Target::RetrySave, Instant::now());
        assert_eq!(outcome.action, StartAction::RetrySave);
        assert!(!harness.start.arrange.save_failed);
    }

    #[test]
    fn a_packaged_app_offers_no_run_as_administrator() {
        let harness = Harness::new(&page_of(1), false);
        let labels = |app: &StartApp| -> Vec<String> {
            harness
                .start
                .app_rows(app)
                .into_iter()
                .map(|row| row.label)
                .collect()
        };
        let packaged = app(
            "Calculator",
            "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
        );
        assert!(!labels(&packaged).contains(&"Run as administrator".to_owned()));
        let desktop = app("Explorer", "Microsoft.Windows.Explorer");
        assert!(labels(&desktop).contains(&"Run as administrator".to_owned()));
    }

    #[test]
    fn all_apps_takes_the_grid_column_and_the_panel_stays() {
        let mut harness = Harness::new(&page_of(1), false);
        let geometry = harness.start.geometry();
        harness.start.open_all_apps();
        let viewport = harness.start.all_apps_viewport();
        assert_eq!(viewport.top, HEADER_TOP + HEADER_HEIGHT);
        assert_eq!((viewport.left, viewport.right), (geometry.column.left, geometry.column.right));
        assert_eq!(viewport.bottom - viewport.top, 48.0 * geometry.rows as f32, "48 per shown row");
        assert_eq!(harness.start.geometry().side, geometry.side);
    }

    #[test]
    fn the_more_menu_turns_the_lock_on_and_off_unless_config_ini_sets_it() {
        let mut harness = Harness::new(&page_of(1), true);
        let lock_row = |harness: &Harness| {
            harness
                .start
                .more_rows()
                .into_iter()
                .find(|row| row.label == "Lock Start layout")
                .expect("the row is there")
        };
        let row = lock_row(&harness);
        assert!(!row.checked);
        assert!(row.action.is_some());
        harness.start.arrange.layout_locked = true;
        assert!(lock_row(&harness).checked);
        harness.start.arrange.lock_set_in_config = true;
        let row = lock_row(&harness);
        assert!(row.action.is_none());
        assert_eq!(row.note.as_deref(), Some("Set in config.ini [start]"));
    }

    #[test]
    fn a_routine_s_menu_runs_it_stops_it_while_it_runs_and_opens_its_editor() {
        use crate::ui::start::edit::MenuAction;
        let mut harness = Harness::new(&page_of(1), false);
        let routine = TileTarget::Routine("r1".to_owned());
        let labels = |harness: &Harness, target: &TileTarget| -> Vec<String> {
            let run = MenuAction::Activate(Target::Row(0));
            harness.start.record_rows(target, run).into_iter().map(|row| row.label).collect()
        };
        assert_eq!(labels(&harness, &routine), ["Run", "Edit routine..."]);
        let command = TileTarget::Command("c1".to_owned());
        assert_eq!(labels(&harness, &command), ["Run", "Edit quick command..."]);
        harness.start.set_routine_progress(Some(crate::ui::RoutineProgress {
            routine: "r1".to_owned(),
            stations: vec![crate::ui::StationState::Running],
            failed: false,
        }));
        assert_eq!(labels(&harness, &routine), ["Run", "Stop routine", "Edit routine..."]);
        let edit = harness.start.record_rows(&routine, MenuAction::Activate(Target::Row(0))).pop().expect("a row");
        assert!(edit.separated, "the editor's row stands apart");
        assert_eq!(edit.action, Some(MenuAction::Request(StartAction::EditRecord(routine))));
    }

    #[test]
    fn a_routine_s_tile_keeps_a_name_and_enter_on_an_empty_one_puts_it_back() {
        use crate::ui::controls::TextEdit;
        use crate::ui::start::edit::NameSubject;
        let tile = StartTile {
            record: Some("tile.t1".to_owned()),
            ..runnable(TileTarget::Routine("work".to_owned()), "Work")
        };
        let mut start = opened(vec![StartItem::Tile(tile)]);
        let address = start.address_of(0, None).expect("an address");
        start.begin_rename(NameSubject::Item(address));
        if let Some(field) = start.arrange.name.as_mut() {
            field.text = TextEdit::default();
        }
        let outcome = start.on_key_at(press(StartKey::Enter, false), Instant::now());
        assert_eq!(outcome.action, StartAction::None, "nothing is renamed");
        let kept = start.arrange.name.as_ref().map(|field| field.text.text().to_owned());
        assert_eq!(kept.as_deref(), Some("Work"), "the field stays, its name back");
    }

    fn runnable(target: TileTarget, label: &str) -> StartTile {
        StartTile {
            label: label.to_owned(),
            target: Some(target),
            record: None,
            target_path: None,
            ..tile(None)
        }
    }

    fn listed(target: TileTarget, name: &str, kind: CommandKind) -> StartCommand {
        StartCommand {
            target,
            name: name.to_owned(),
            line: String::new(),
            kind,
            steps: 2,
            usable: true,
            search: None,
            path: None,
            app: None,
        }
    }

    #[test]
    fn a_routine_or_a_command_in_a_folder_runs_as_it_does_on_the_page() {
        let routine = TileTarget::Routine("work".to_owned());
        let command = TileTarget::Command("build".to_owned());
        let tiles = vec![
            runnable(routine.clone(), "Work"),
            runnable(command.clone(), "Build"),
        ];
        let mut items: Vec<StartItem> = tiles.iter().cloned().map(StartItem::Tile).collect();
        items.push(StartItem::Folder {
            name: "Runs".to_owned(),
            size: TileSize::Medium.footprint(),
            tiles,
            hidden: 0,
            record: "folder.runs".to_owned(),
        });
        let mut start = opened(items);
        start.runs.commands = CommandContent {
            commands: vec![
                listed(routine.clone(), "Work", CommandKind::Routine),
                listed(command.clone(), "Build", CommandKind::Run),
            ],
            ..CommandContent::default()
        };
        let now = Instant::now();
        for (index, (target, label)) in [(routine, "Work"), (command, "Build")]
            .into_iter()
            .enumerate()
        {
            let expected = StartAction::Run(StartRun::Command {
                target,
                label: label.to_owned(),
            });
            assert_eq!(
                start.activate_target(Target::Tile(index), now).action,
                expected
            );
            start.open_folder(2);
            assert_eq!(
                start.activate_target(Target::FolderItem(index), now).action,
                expected,
                "a click in the folder"
            );
            start.focus = Some(Target::FolderItem(index));
            assert_eq!(
                start.on_key_at(press(StartKey::Enter, false), now).action,
                expected,
                "Enter in the folder"
            );
        }
    }

    /// A medium group of two on the page, and a 12 x 4 tab panel under it
    /// whose tab holds another group.
    const GROUPS: &str = "[page.p1]\norder = 1\n\
        [folder.f]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = medium\nname = Box\n\
        [tile.a]\nparent = folder.f\norder = 1\nsize = medium\ntarget = app:A!App\nlabel = A\n\
        [tile.b]\nparent = folder.f\norder = 2\nsize = medium\ntarget = app:B!App\nlabel = B\n\
        [container.c]\nparent = page.p1\norder = 2\ncol = 0\nrow = 2\nsize = 12x4\n\
        [tab.one]\nparent = container.c\norder = 1\nname = One\n\
        [folder.g]\nparent = tab.one\norder = 1\ncol = 0\nrow = 0\nsize = medium\nname = Inner\n\
        [tile.c]\nparent = folder.g\norder = 1\nsize = medium\ntarget = app:C!App\nlabel = C\n";

    /// Choose "Open group" in the menu of `target`.
    fn open_group_from_menu(harness: &mut Harness, target: Target) {
        let anchor = crate::render::LogicalPoint { x: 40.0, y: 140.0 };
        harness.start.open_menu_on(Some(target), anchor);
        let menu = harness.start.arrange.menu.as_ref().expect("the group's menu opens");
        let row = menu.rows.iter().position(|row| row.label == "Open group").expect("Open group is there");
        let outcome = harness.start.activate_menu_row(row, harness.now);
        harness.apply(outcome);
    }

    #[test]
    fn open_group_opens_its_panel_in_edit_mode_on_the_page_and_in_a_tab() {
        for editing in [true, false] {
            let mut harness = Harness::new(GROUPS, editing);
            open_group_from_menu(&mut harness, Target::Tile(0));
            let open = harness.start.arrange.folder.map(|open| (open.index, open.inner));
            assert_eq!(open, Some((0, None)), "editing {editing}");
            assert_eq!(harness.start.arrange.editing, editing, "the mode stays");
            harness.settle_transients();
            assert!(harness.start.arrange.folder.is_none());
            open_group_from_menu(&mut harness, Target::Inner(1, 0));
            let open = harness.start.arrange.folder.map(|open| (open.index, open.inner));
            assert_eq!(open, Some((1, Some(0))), "in its tab, editing {editing}");
        }
    }

    #[test]
    fn a_group_opened_from_its_menu_in_edit_mode_is_edited_there() {
        let mut harness = Harness::new(GROUPS, true);
        open_group_from_menu(&mut harness, Target::Tile(0));
        // Its name renames on a click, as in a group a drop opened.
        let now = harness.now;
        harness.start.activate_target(Target::FolderName, now);
        assert!(harness.start.arrange.name.is_some(), "the name field opens");
        harness.settle_transients();
        // A tile dragged out of it lands on the page.
        open_group_from_menu(&mut harness, Target::Tile(0));
        let slot = harness.start.folder_item_rect(0).expect("the panel shows");
        let from = crate::render::LogicalPoint { x: slot.left + 44.0, y: slot.top + 44.0 };
        let to = crate::render::LogicalPoint { x: 500.0, y: 440.0 };
        harness.lift_to(from, to);
        harness.release(to);
        assert!(
            matches!(harness.edits.last(), Some(crate::config::LayoutEdit::Place { item, .. }) if item.folder_index == Some(0)),
            "{:?}",
            harness.edits
        );
    }

    #[test]
    fn a_click_or_enter_on_a_group_in_edit_mode_focuses_it_and_opens_nothing() {
        let mut harness = Harness::new(GROUPS, true);
        let now = harness.now;
        harness.start.activate_target(Target::Tile(0), now);
        assert_eq!(harness.start.focus, Some(Target::Tile(0)));
        assert!(harness.start.arrange.folder.is_none());
        harness.start.on_key_at(press(StartKey::Enter, false), now);
        assert!(harness.start.arrange.folder.is_none());
    }
}
