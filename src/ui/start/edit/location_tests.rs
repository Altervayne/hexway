//! "Open file location" on a tile's menu: which tiles offer it, which program
//! it names, and where it stays out (edit mode, a path Start probed as
//! missing, a target with no file). Nothing here opens Explorer: the row only
//! names the run.

#[cfg(test)]
mod tests {
    use super::super::super::drag::Spot;
    use super::super::super::drag::drag_harness::Harness;
    use super::super::super::start_menu_copy::{ADD_TO_SIDE, OPEN};
    use super::super::menu_row::{MenuAction, MenuRow};
    use crate::config::StartItem;
    use crate::ui::copy::OPEN_FILE_LOCATION;
    use crate::ui::start::apps::{AppList, StartApp, TileIdentity};
    use crate::ui::start::start_tests::press;
    use crate::ui::start::{IconOf, StartKey, StartRun, Target, TileStatus};

    /// Tiles of every kind on the page, a group holding a path tile and a URL
    /// tile, and a panel whose tab holds a path tile.
    const LAYOUT: &str = "[command.c1]\nkind = run\nname = Build\nprogram = C:\\Tools\\build.exe\n\
        [routine.work]\nname = Work\n[page.p1]\norder = 1\n\
        [tile.path]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = path:C:\\Tools\\a.exe\nlabel = Path\n\
        [tile.listed]\nparent = page.p1\norder = 2\ncol = 2\nrow = 0\nsize = medium\ntarget = app:Listed!App\nlabel = Listed\ntarget_path = C:\\Old\\listed.exe\n\
        [tile.gone]\nparent = page.p1\norder = 3\ncol = 4\nrow = 0\nsize = medium\ntarget = app:Gone!App\nlabel = Gone\ntarget_path = C:\\Old\\gone.exe\n\
        [tile.store]\nparent = page.p1\norder = 4\ncol = 6\nrow = 0\nsize = medium\ntarget = app:Store!App\nlabel = Store\ntarget_path = C:\\Program Files\\WindowsApps\\Pkg\\store.exe\n\
        [tile.builtin]\nparent = page.p1\norder = 5\ncol = 8\nrow = 0\nsize = medium\ntarget = builtin:control_panel\nlabel = Builtin\n\
        [tile.link]\nparent = page.p1\norder = 6\ncol = 10\nrow = 0\nsize = medium\ntarget = url:https://example.com\nlabel = Link\n\
        [tile.work]\nparent = page.p1\norder = 7\ncol = 0\nrow = 2\nsize = medium\ntarget = routine.work\nlabel = Work\n\
        [tile.build]\nparent = page.p1\norder = 8\ncol = 2\nrow = 2\nsize = medium\ntarget = command.c1\nlabel = Build\n\
        [tile.relative]\nparent = page.p1\norder = 9\ncol = 4\nrow = 2\nsize = medium\ntarget = path:tools\\rel.exe\nlabel = Relative\n\
        [folder.f]\nparent = page.p1\norder = 10\ncol = 6\nrow = 2\nsize = medium\nname = Box\n\
        [tile.boxed]\nparent = folder.f\norder = 1\nsize = medium\ntarget = path:C:\\Tools\\boxed.exe\nlabel = Boxed\n\
        [tile.boxlink]\nparent = folder.f\norder = 2\nsize = medium\ntarget = url:https://example.com\nlabel = BoxLink\n\
        [tile.frame]\nparent = page.p1\norder = 11\ncol = 8\nrow = 2\nsize = medium\ntarget = app:Frame!App\nlabel = Frame\ntarget_path = C:\\Windows\\System32\\ApplicationFrameHost.exe\n\
        [container.c]\nparent = page.p1\norder = 12\ncol = 0\nrow = 6\nsize = 8x4\n\
        [tab.one]\nparent = container.c\norder = 1\nname = One\n\
        [tile.tabbed]\nparent = tab.one\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = path:C:\\Tools\\tabbed.exe\nlabel = Tabbed\n";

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

    fn harness(editing: bool) -> Harness {
        Harness::new(LAYOUT, editing)
    }

    /// The page spot of the tile or group labelled `label`.
    fn spot_of(harness: &Harness, label: &str) -> Spot {
        let index = harness.start.layout.pages[0].items.iter().position(|item| match item {
            StartItem::Tile(tile) => tile.label == label,
            StartItem::Folder { name, .. } => name == label,
            _ => false,
        });
        Spot::page(index.unwrap_or_else(|| panic!("a tile labelled {label}")))
    }

    fn location_row_of(harness: &Harness, rows: &[MenuRow]) -> Option<MenuAction> {
        let label = harness.start.text(OPEN_FILE_LOCATION);
        rows.iter().find(|row| row.label == label).and_then(|row| row.action.clone())
    }

    /// The program the tile's row names, or `None` with no row.
    fn location_on_page(harness: &Harness, label: &str) -> Option<String> {
        let rows = harness.start.tile_rows(spot_of(harness, label));
        match location_row_of(harness, &rows) {
            Some(MenuAction::Run(StartRun::OpenLocation { path, .. })) => Some(path),
            Some(other) => panic!("the row runs {other:?}"),
            None => None,
        }
    }

    #[test]
    fn a_path_tile_offers_its_folder_with_the_exact_run() {
        let harness = harness(false);
        let rows = harness.start.tile_rows(spot_of(&harness, "Path"));
        assert_eq!(
            location_row_of(&harness, &rows),
            Some(MenuAction::Run(StartRun::OpenLocation {
                path: r"C:\Tools\a.exe".to_owned(),
                label: "Path".to_owned(),
            }))
        );
    }

    #[test]
    fn the_row_follows_open_and_leads_the_side_panel_row() {
        let harness = harness(false);
        let rows = harness.start.tile_rows(spot_of(&harness, "Path"));
        let position = |key| {
            let label = harness.start.text(key);
            rows.iter().position(|row| row.label == label)
        };
        let open = position(OPEN).expect("Open");
        assert_eq!(position(OPEN_FILE_LOCATION), Some(open + 1));
        assert_eq!(position(ADD_TO_SIDE), Some(open + 2));
        assert!(!rows[open + 1].separated);
    }

    #[test]
    fn an_app_tile_uses_the_listed_program_over_its_stored_one() {
        let mut harness = harness(false);
        harness.start.apps = AppList {
            apps: vec![listed("Listed!App", Some(r"C:\New\listed.exe"))],
            known: true,
            identities: Vec::new(),
        };
        assert_eq!(location_on_page(&harness, "Listed").as_deref(), Some(r"C:\New\listed.exe"));
    }

    #[test]
    fn a_listed_app_without_a_program_falls_back_to_the_stored_one() {
        let mut harness = harness(false);
        harness.start.apps = AppList {
            apps: vec![listed("Listed!App", None)],
            known: true,
            identities: Vec::new(),
        };
        assert_eq!(location_on_page(&harness, "Listed").as_deref(), Some(r"C:\Old\listed.exe"));
    }

    #[test]
    fn a_gone_app_uses_the_program_it_was_pinned_from() {
        let mut harness = harness(false);
        harness.start.apps = AppList { apps: Vec::new(), known: true, identities: Vec::new() };
        assert_eq!(location_on_page(&harness, "Gone").as_deref(), Some(r"C:\Old\gone.exe"));
    }

    #[test]
    fn a_rematched_app_gives_its_own_program() {
        let mut harness = harness(false);
        harness.start.apps = AppList {
            apps: vec![listed("Moved!App", Some(r"C:\New\moved.exe"))],
            known: true,
            identities: vec![TileIdentity {
                parsing_name: "Gone!App".to_owned(),
                target_path: Some(r"C:\Old\gone.exe".to_owned()),
                name: Some("Moved".to_owned()),
                icon: IconOf::App("Moved!App".to_owned()),
                app: Some("Moved!App".to_owned()),
                update_to: None,
            }],
        };
        assert_eq!(location_on_page(&harness, "Gone").as_deref(), Some(r"C:\New\moved.exe"));
    }

    #[test]
    fn a_packaged_app_with_no_shortcut_offers_nothing() {
        let mut harness = harness(false);
        harness.start.apps = AppList {
            apps: vec![listed("Store!App", None)],
            known: true,
            identities: Vec::new(),
        };
        assert_eq!(location_on_page(&harness, "Store"), None);
    }

    #[test]
    fn a_tile_that_stored_the_frame_host_offers_nothing() {
        let mut harness = harness(false);
        harness.start.apps = AppList { apps: Vec::new(), known: true, identities: Vec::new() };
        assert_eq!(location_on_page(&harness, "Frame"), None, "gone");
        harness.start.apps = AppList {
            apps: vec![listed("Frame!App", None)],
            known: true,
            identities: Vec::new(),
        };
        assert_eq!(location_on_page(&harness, "Frame"), None, "listed, without a shortcut");
    }

    #[test]
    fn a_target_with_no_file_offers_nothing() {
        let harness = harness(false);
        for label in ["Builtin", "Link", "Work", "Build", "Relative", "Box"] {
            assert_eq!(location_on_page(&harness, label), None, "{label}");
        }
    }

    #[test]
    fn a_path_probed_as_missing_offers_nothing() {
        let mut harness = harness(false);
        let path = r"C:\Tools\a.exe".to_owned();
        assert!(location_on_page(&harness, "Path").is_some());
        for status in [TileStatus::Missing, TileStatus::DriveUnavailable] {
            harness.start.set_statuses(vec![(path.clone(), status)]);
            assert_eq!(location_on_page(&harness, "Path"), None, "{status:?}");
        }
        harness.start.set_statuses(Vec::new());
        assert!(location_on_page(&harness, "Path").is_some(), "found again");
    }

    #[test]
    fn a_gone_app_whose_program_is_probed_as_missing_offers_nothing() {
        let mut harness = harness(false);
        harness.start.apps = AppList { apps: Vec::new(), known: true, identities: Vec::new() };
        harness.start.set_statuses(vec![(r"c:\old\GONE.exe".to_owned(), TileStatus::Missing)]);
        assert_eq!(location_on_page(&harness, "Gone"), None);
    }

    #[test]
    fn a_tab_tile_and_a_group_tile_offer_it_and_edit_mode_hides_it_everywhere() {
        for editing in [false, true] {
            let mut harness = harness(editing);
            let on_page = location_on_page(&harness, "Path");
            assert_eq!(on_page.is_some(), !editing, "on the page, editing {editing}");

            let panel = harness.start.layout.pages[0].items.len() - 1;
            let in_tab = harness.start.tile_rows(Spot { index: panel, inner: Some(0) });
            assert!(!in_tab.is_empty());
            assert_eq!(
                location_row_of(&harness, &in_tab),
                (!editing).then(|| MenuAction::Run(StartRun::OpenLocation {
                    path: r"C:\Tools\tabbed.exe".to_owned(),
                    label: "Tabbed".to_owned(),
                })),
                "in a tab, editing {editing}"
            );

            let Spot { index: group, .. } = spot_of(&harness, "Box");
            harness.start.open_folder(group);
            let in_group = harness.start.folder_item_rows(0);
            assert_eq!(
                location_row_of(&harness, &in_group),
                (!editing).then(|| MenuAction::Run(StartRun::OpenLocation {
                    path: r"C:\Tools\boxed.exe".to_owned(),
                    label: "Boxed".to_owned(),
                })),
                "in an open group, editing {editing}"
            );
            let url_in_group = harness.start.folder_item_rows(1);
            assert_eq!(location_row_of(&harness, &url_in_group), None, "a URL in a group");
        }
    }

    #[test]
    fn the_keyboard_menu_key_opens_the_same_rows() {
        let mut harness = harness(false);
        let Spot { index, .. } = spot_of(&harness, "Path");
        harness.start.focus = Some(Target::Tile(index));
        harness.start.on_key(press(StartKey::ContextMenu, false));
        let keyed = harness.start.arrange.menu.as_ref().expect("the menu opens").rows.clone();
        assert_eq!(keyed, harness.start.tile_rows(Spot::page(index)));
        assert!(location_row_of(&harness, &keyed).is_some());
    }
}
