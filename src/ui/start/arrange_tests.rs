//! Arranging around the edges: an app tile whose app is gone opens the
//! program it was pinned from, the footer's chip after an undo offers Redo,
//! Retry after a failed save, no "Run as administrator" for a packaged app,
//! All apps taking the band's place, and the "..." menu's Lock Start layout.

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use crate::config::{StartTile, TileSize, TileTarget};
    use crate::ui::start::apps::{AppList, StartApp};
    use crate::ui::start::drag::drag_harness::{Harness, page_of};
    use crate::ui::start::edit::Landing;
    use crate::ui::start::geometry::{CHIP_TOP, HEADER_HEIGHT};
    use crate::ui::start::tiles::{activate, tile_problem};
    use crate::ui::start::{StartAction, StartRun, Target, TileStatus};

    fn app(name: &str, parsing_name: &str) -> StartApp {
        StartApp {
            name: name.to_owned(),
            parsing_name: parsing_name.to_owned(),
            link_target: None,
            is_new: false,
        }
    }

    fn tile(target_path: Option<&str>) -> StartTile {
        StartTile {
            size: TileSize::Medium,
            label: "Tool".to_owned(),
            target: Some(TileTarget::App("Vendor.Tool".to_owned())),
            locked: false,
            record: Some("tile.t".to_owned()),
            label_from_app: false,
            target_path: target_path.map(str::to_owned),
        }
    }

    #[test]
    fn an_app_that_is_gone_opens_the_program_it_was_pinned_from() {
        let gone = AppList {
            apps: vec![app("Other", "Other.App")],
            known: true,
        };
        let pinned = tile(Some(r"C:\Tools\tool.exe"));
        assert_eq!(tile_problem(&pinned, &[], &gone), None);
        assert_eq!(
            activate(&pinned, &gone),
            StartAction::Run(StartRun::Open {
                target: TileTarget::Path(r"C:\Tools\tool.exe".to_owned()),
                label: "Tool".to_owned(),
            })
        );
        let missing = [(r"C:\Tools\tool.exe".to_owned(), TileStatus::Missing)];
        assert_eq!(
            tile_problem(&pinned, &missing, &gone),
            Some("Not installed")
        );
        let bare = tile(None);
        assert_eq!(tile_problem(&bare, &[], &gone), Some("Not installed"));
        assert_eq!(activate(&bare, &gone), StartAction::None);
        let installed = AppList {
            apps: vec![app("Tool", "vendor.tool")],
            known: true,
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
    fn all_apps_takes_the_place_of_the_band() {
        let mut harness = Harness::new(&page_of(1), false);
        harness.start.open_all_apps();
        assert_eq!(harness.start.header_top(), CHIP_TOP);
        assert_eq!(
            harness.start.all_apps_viewport().top,
            CHIP_TOP + HEADER_HEIGHT
        );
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
}
