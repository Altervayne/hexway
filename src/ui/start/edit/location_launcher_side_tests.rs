//! "Open file location" on a launcher's tile, a quick command's tile and a side
//! panel item: which ones offer it, the program each names (a launcher's
//! target, a path a quick command opens, a listed app's shortcut target), and
//! where it stays out (a target with no file, a packaged app, a path probed as
//! missing, edit mode).

#[cfg(test)]
mod tests {
    use super::super::super::drag::Spot;
    use super::super::super::drag::drag_harness::Harness;
    use super::super::super::start_menu_copy::RUN;
    use super::super::menu_row::{MenuAction, MenuRow};
    use crate::config::{LauncherEntry, StartItem, TileTarget, resolve_start_layout};
    use crate::ui::QuickAction;
    use crate::ui::copy::OPEN_FILE_LOCATION;
    use crate::ui::start::apps::{AppList, StartApp};
    use crate::ui::start::start_tests::opened;
    use crate::ui::start::{CommandKind, Start, StartCommand, StartRun, Target, TileStatus};
    use crate::ui::start::commands::{SideSlot, SideTarget};

    // ===================
    //  Launcher tiles.
    // ===================

    fn launcher(name: &str, target: &str) -> LauncherEntry {
        LauncherEntry {
            section_name: format!("launcher.{name}"),
            label: name.to_owned(),
            target: target.to_owned(),
        }
    }

    /// Start showing `launchers` as tiles on its first page.
    fn launchers_shown(launchers: Vec<LauncherEntry>, editing: bool) -> Harness {
        let mut harness = Harness::new("[page.p1]\norder = 1\n", editing);
        harness.start.layout = resolve_start_layout(harness.store.start(), &launchers);
        harness.start.runs.commands.launchers = launchers;
        harness
    }

    fn location_of_row(start: &Start, rows: &[MenuRow]) -> Option<MenuAction> {
        let label = start.text(OPEN_FILE_LOCATION);
        rows.iter().find(|row| row.label == label).and_then(|row| row.action.clone())
    }

    /// What the row of the launcher tile labelled `label` runs, or `None`
    /// with no row.
    fn launcher_row(harness: &Harness, label: &str) -> Option<MenuAction> {
        let index = harness.start.layout.pages[0].items.iter().position(|item| match item {
            StartItem::Tile(tile) => tile.label == label && matches!(tile.target, Some(TileTarget::Launcher(_))),
            _ => false,
        });
        let index = index.unwrap_or_else(|| panic!("a launcher tile labelled {label}"));
        location_of_row(&harness.start, &harness.start.tile_rows(Spot::page(index)))
    }

    fn opens(path: &str, label: &str) -> Option<MenuAction> {
        Some(MenuAction::Run(StartRun::OpenLocation {
            path: path.to_owned(),
            label: label.to_owned(),
        }))
    }

    #[test]
    fn a_launcher_with_a_full_path_offers_its_folder_and_one_on_the_path_offers_nothing() {
        let harness = launchers_shown(
            vec![
                launcher("Tools", r"C:\Tools\tool.exe"),
                launcher("Terminal", "wt.exe"),
                launcher("Docs", "https://example.com"),
                launcher("Store", r"C:\Program Files\WindowsApps\Pkg_1\store.exe"),
            ],
            false,
        );
        assert_eq!(launcher_row(&harness, "Tools"), opens(r"C:\Tools\tool.exe", "Tools"));
        for label in ["Terminal", "Docs", "Store"] {
            assert_eq!(launcher_row(&harness, label), None, "{label}");
        }
    }

    #[test]
    fn a_launcher_tile_offers_nothing_in_edit_mode_or_once_its_target_is_probed_missing() {
        let mut harness = launchers_shown(vec![launcher("Tools", r"C:\Tools\tool.exe")], true);
        assert_eq!(launcher_row(&harness, "Tools"), None, "edit mode");
        harness = launchers_shown(vec![launcher("Tools", r"C:\Tools\tool.exe")], false);
        harness.start.set_statuses(vec![(r"c:\tools\TOOL.exe".to_owned(), TileStatus::Missing)]);
        assert_eq!(launcher_row(&harness, "Tools"), None, "missing");
    }

    #[test]
    fn a_launcher_start_was_not_handed_offers_nothing() {
        let mut harness = launchers_shown(vec![launcher("Tools", r"C:\Tools\tool.exe")], false);
        harness.start.runs.commands.launchers.clear();
        assert_eq!(launcher_row(&harness, "Tools"), None);
    }

    // ===================
    //  Side panel items.
    // ===================

    fn command(id: &str, kind: CommandKind, path: Option<&str>, app: Option<&str>) -> StartCommand {
        StartCommand {
            target: TileTarget::Command(id.to_owned()),
            name: id.to_owned(),
            line: String::new(),
            kind,
            steps: 0,
            usable: true,
            search: None,
            path: path.map(str::to_owned),
            app: app.map(str::to_owned),
        }
    }

    fn listed(parsing_name: &str, link_target: Option<&str>) -> StartApp {
        StartApp {
            name: parsing_name.to_owned(),
            parsing_name: parsing_name.to_owned(),
            link_target: link_target.map(str::to_owned),
            module: None,
            is_new: false,
            jump_id: parsing_name.to_owned(),
        }
    }

    /// Start with every kind of side panel item: each quick command with its
    /// name, then a routine and a Hexway action in an icon row.
    fn side_start() -> Start {
        let mut start = opened(Vec::new());
        fill_side(&mut start);
        start
    }

    fn fill_side(start: &mut Start) {
        let commands = vec![
            command("file", CommandKind::Open, Some(r"C:\Notes\notes.txt"), None),
            command("listed", CommandKind::App, None, Some("Listed!App")),
            command("unlisted", CommandKind::App, None, Some("Unlisted!App")),
            command("store", CommandKind::App, None, Some("Store!App")),
            command("link", CommandKind::Link, None, None),
            command("build", CommandKind::Run, None, None),
            command("relative", CommandKind::Open, Some(r"notes\a.txt"), None),
        ];
        start.runs.commands.side = commands.iter().map(|command| SideSlot::Action(SideTarget::Command(command.target.clone()))).collect();
        start.runs.commands.commands = commands;
        let routine = SideTarget::Command(TileTarget::Routine("work".to_owned()));
        let lock = SideTarget::Action { label: "Lock".to_owned(), action: QuickAction::Lock };
        start.runs.commands.side.push(SideSlot::Icons(vec![routine, lock]));
        start.apps = AppList {
            apps: vec![listed("Listed!App", Some(r"C:\Apps\listed.exe")), listed("Store!App", None)],
            known: true,
            identities: Vec::new(),
        };
    }

    /// What the row of the item named `id` runs, or `None` with no row.
    fn side_row(start: &Start, id: &str) -> Option<MenuAction> {
        let index = start.runs.commands.side.iter().position(|item| {
            *item == SideSlot::Action(SideTarget::Command(TileTarget::Command(id.to_owned())))
        });
        let index = index.unwrap_or_else(|| panic!("an item running {id}"));
        location_of_row(start, &start.side_item_rows(Target::SideItem(index)))
    }

    #[test]
    fn an_item_opening_a_file_offers_its_folder_just_after_run() {
        let start = side_start();
        assert_eq!(side_row(&start, "file"), opens(r"C:\Notes\notes.txt", "file"));
        let rows = start.side_item_rows(Target::SideItem(0));
        let position = |label: &str| rows.iter().position(|row| row.label == label);
        let run = position(start.text(RUN)).expect("Run");
        assert_eq!(position(start.text(OPEN_FILE_LOCATION)), Some(run + 1));
    }

    #[test]
    fn an_item_opening_an_app_offers_the_listed_program_and_a_packaged_or_gone_one_nothing() {
        let start = side_start();
        assert_eq!(side_row(&start, "listed"), opens(r"C:\Apps\listed.exe", "listed"));
        assert_eq!(side_row(&start, "unlisted"), None, "no longer listed");
        assert_eq!(side_row(&start, "store"), None, "a packaged app has no shortcut target");
    }

    #[test]
    fn an_item_with_no_file_offers_nothing() {
        let start = side_start();
        for id in ["link", "build", "relative"] {
            assert_eq!(side_row(&start, id), None, "{id}");
        }
        let icons = start.runs.commands.side.len() - 1;
        for entry in [0, 1] {
            let rows = start.side_item_rows(Target::SideIcon(icons, entry));
            assert!(!rows.is_empty());
            assert_eq!(location_of_row(&start, &rows), None, "icon {entry}");
        }
    }

    #[test]
    fn a_quick_command_s_tile_offers_what_its_side_panel_item_offers() {
        let ids = ["file", "listed", "unlisted", "store", "link", "build", "relative"];
        let mut layout = String::from("[page.p1]\norder = 1\n");
        for (order, id) in ids.iter().enumerate() {
            layout.push_str(&format!("[command.{id}]\nkind = open\ntarget = path:C:\\{id}.exe\n"));
            layout.push_str(&format!(
                "[tile.{id}]\nparent = page.p1\norder = {}\ncol = {}\nrow = 0\nsize = small\ntarget = command.{id}\nlabel = {id}\n",
                order + 1,
                order
            ));
        }
        let mut harness = Harness::new(&layout, false);
        fill_side(&mut harness.start);
        let path_of = |action: Option<MenuAction>| match action {
            Some(MenuAction::Run(StartRun::OpenLocation { path, .. })) => Some(path),
            _ => None,
        };
        for (index, id) in ids.iter().enumerate() {
            let tile = location_of_row(&harness.start, &harness.start.tile_rows(Spot::page(index)));
            assert_eq!(path_of(tile), path_of(side_row(&harness.start, id)), "{id}");
        }
        let tile = location_of_row(&harness.start, &harness.start.tile_rows(Spot::page(0)));
        assert_eq!(path_of(tile).as_deref(), Some(r"C:\Notes\notes.txt"), "Start's view of the command decides");
    }

    #[test]
    fn edit_mode_and_a_path_probed_missing_hide_it() {
        let mut start = side_start();
        start.set_statuses(vec![(r"C:\Notes\notes.txt".to_owned(), TileStatus::DriveUnavailable)]);
        assert_eq!(side_row(&start, "file"), None, "missing");
        start.set_statuses(Vec::new());
        start.enter_edit_mode();
        assert_eq!(side_row(&start, "file"), None, "edit mode");
        assert_eq!(side_row(&start, "listed"), None, "edit mode");
    }
}
