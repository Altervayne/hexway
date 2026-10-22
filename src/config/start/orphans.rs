//! The layout records whose parent is missing or not used, reported once
//! per parent as the file is read. They are not shown, and their lines stay
//! in the file as written, so the parent coming back shows them again.

// -- Crate Imports --
use super::layout_records::TileParent;
use super::{StartProblem, StartRecordSink, StartRecords};

/// Report, once per parent, the folders, labels, tiles, tab panels and tabs
/// whose page, folder, panel or tab is missing or not used.
pub(super) fn report_orphans(records: &StartRecords, sink: &mut StartRecordSink<'_>) {
    let page_exists = |id: &str| records.pages.iter().any(|page| page.id == id);
    let panel_shown = |id: &str| {
        records
            .containers
            .iter()
            .any(|container| container.id == id && page_exists(&container.page))
    };
    let tab_shown = |id: &str| {
        records
            .tabs
            .iter()
            .any(|tab| tab.id == id && panel_shown(&tab.container))
    };
    let place_shown = |parent: &TileParent| match parent {
        TileParent::Page(page) => page_exists(page),
        TileParent::Tab(tab) => tab_shown(tab),
        TileParent::Folder(_) => false,
    };
    let folder_shown = |id: &str| {
        records
            .folders
            .iter()
            .any(|folder| folder.id == id && place_shown(&folder.parent))
    };
    let mut orphans: Vec<(String, usize, usize)> = Vec::new();
    let mut note = |parent: String, line_number: usize| match orphans
        .iter_mut()
        .find(|(name, _, _)| *name == parent)
    {
        Some((_, count, _)) => *count += 1,
        None => orphans.push((parent, 1, line_number)),
    };
    for container in records.containers.iter().filter(|container| !page_exists(&container.page)) {
        note(format!("page.{}", container.page), container.line_number);
    }
    for tab in records.tabs.iter().filter(|tab| !panel_shown(&tab.container)) {
        note(format!("container.{}", tab.container), tab.line_number);
    }
    for (parent, line_number) in records
        .folders
        .iter()
        .map(|folder| (&folder.parent, folder.line_number))
        .chain(records.labels.iter().map(|label| (&label.parent, label.line_number)))
        .chain(records.tiles.iter().map(|tile| (&tile.parent, tile.line_number)))
    {
        let shown = match parent {
            TileParent::Folder(folder) => folder_shown(folder),
            place => place_shown(place),
        };
        if !shown {
            note(parent.section(), line_number);
        }
    }
    for (parent, count, line_number) in orphans {
        sink.problem_at(line_number, &parent, StartProblem::OrphansOf { count });
    }
}
