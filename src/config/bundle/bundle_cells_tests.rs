//! A setup file's cells at their worst: a cell far past the grid is left out
//! of the import rather than carried, and a locked launcher tile replaced
//! onto a page the file fills still shows, on the grid, and is said.

use super::ImportMode;
use super::bundle_hostile_tests::{applied, import_with, written};
use crate::config::config_file::LauncherEntry;
use crate::config::start::{StartItem, StartLayout, on_grid, resolve_start_layout};
use crate::config::{StoreOperation, store_from_text};

const HEAD: &str = "[export]\nschema = 1\nparts = look, bar, start, commands, keyboard\n";

/// Every item's record and cell, across the pages.
fn placed(layout: &StartLayout) -> Vec<(Option<String>, bool)> {
    let mut found = Vec::new();
    for page in &layout.pages {
        for (item, cell) in page.items.iter().zip(&page.cells) {
            let record = match item {
                StartItem::Tile(tile) => tile.record.clone(),
                StartItem::Folder { record, .. } => Some(record.clone()),
            };
            found.push((record, on_grid(*cell)));
        }
    }
    found
}

#[test]
fn a_locked_tile_replaced_onto_a_full_page_shows_on_the_grid_and_leaves_its_old_cell() {
    let store = store_from_text(
        "[page.p]\norder = 1\n[tile.locked]\nparent = page.p\norder = 1\n\
         target = config:launcher.Terminal\ncol = 0\nrow = 0\n",
    );
    let mut text = format!("{HEAD}[page.q]\norder = 1\n");
    for index in 0..6 {
        text.push_str(&format!(
            "[tile.t{index}]\nparent = page.q\norder = {}\nsize = large\ncol = {}\nrow = {}\n\
             target = app:T{index}\n",
            index + 1,
            (index % 3) * 4,
            (index / 3) * 4
        ));
    }
    let plan = import_with(&store, &text, &[], ImportMode::ReplacePages);
    for key in ["col", "row"] {
        let removed = plan.operations.iter().any(|operation| {
            matches!(
                operation,
                StoreOperation::RemoveKey { section, key: removed }
                    if section == "tile.locked" && removed == key
            )
        });
        assert!(removed, "the locked tile leaves its {key}");
    }
    let after = applied(&store, &plan);
    let launchers = vec![LauncherEntry {
        section_name: "launcher.Terminal".to_owned(),
        label: "Terminal".to_owned(),
        target: "wt.exe".to_owned(),
    }];
    let layout = resolve_start_layout(after.start(), &launchers);
    let shown = placed(&layout);
    assert!(
        shown.contains(&(Some("tile.locked".to_owned()), true)),
        "{shown:?}"
    );
    assert!(shown.iter().all(|(_, inside)| *inside), "{shown:?}");
    assert_eq!(layout.notice.spilled, 1, "and Start says where it went");
}

#[test]
fn a_cell_far_past_the_grid_is_left_out_of_the_import() {
    let text = format!(
        "{HEAD}[page.q]\norder = 1\n[tile.t]\nparent = page.q\norder = 1\n\
         col = 4294967295\nrow = 0\ntarget = app:Mail\n\
         [tile.u]\nparent = page.q\norder = 2\ncol = 3\nrow = 4294967295\ntarget = app:Maps\n"
    );
    let store = store_from_text("");
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    let lines = written(&plan);
    assert!(!lines.contains("4294967295"), "{lines}");
    let after = applied(&store, &plan);
    let layout = resolve_start_layout(after.start(), &[]);
    let shown = placed(&layout);
    assert!(shown.iter().all(|(_, inside)| *inside), "{shown:?}");
}
