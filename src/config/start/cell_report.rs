//! The cells a hand edit got wrong, reported once as the file is read: a
//! page's tile or folder naming a cell off the grid, or one an earlier record
//! on the page holds, and a record with no room on its page. Each still
//! shows, at the nearest free place or on a later page, and its lines stay in
//! the file as written until the next edit writes where it shows. The report
//! resolves the pages exactly as the layout does; `config.ini` is read apart
//! from this file, so every launcher a tile names counts as there.

// -- Crate Imports --
use super::grid::{at, on_grid as inside};
use super::grid_pages::resolve_pages;
use super::layout::{page_wants, shown_pages};
use super::target::TileTarget;
use super::{StartProblem, StartRecordSink, StartRecords};
use crate::config::config_file::LauncherEntry;

/// Report every page child whose cell had to move or that has no room.
pub(super) fn report_cell_clashes(records: &StartRecords, sink: &mut StartRecordSink<'_>) {
    let pages = shown_pages(records, &named_launchers(records));
    let wanted = page_wants(&pages);
    let cells = resolve_pages(&wanted);
    let named = |page: usize, index: usize| {
        let record = pages[page].1[index].0.record()?;
        Some((line_of(records, record)?, record))
    };
    for &(page, index) in &cells.moved {
        let Some((line, record)) = named(page, index) else {
            continue;
        };
        let child = wanted[page][index];
        let on_grid = child
            .cell
            .is_some_and(|cell| inside(at(cell, child.footprint.cells())));
        sink.problem_at(line, record, StartProblem::CellMoved { taken: on_grid });
    }
    for &(page, index) in &cells.spilled {
        let Some((line, record)) = named(page, index) else {
            continue;
        };
        let shown_on = cells.placed[page][index].0 + 1;
        sink.problem_at(line, record, StartProblem::NoRoom { page: shown_on });
    }
}

/// A launcher for every one a tile names.
fn named_launchers(records: &StartRecords) -> Vec<LauncherEntry> {
    records
        .tiles
        .iter()
        .filter_map(|tile| match &tile.target {
            Some(TileTarget::Launcher(section)) => Some(LauncherEntry {
                section_name: section.clone(),
                label: String::new(),
                target: String::new(),
            }),
            _ => None,
        })
        .collect()
}

/// The line `record` (`tile.<id>` or `folder.<id>`) starts on.
fn line_of(records: &StartRecords, record: &str) -> Option<usize> {
    if let Some(id) = record.strip_prefix("tile.") {
        return records
            .tiles
            .iter()
            .find(|tile| tile.id == id)
            .map(|tile| tile.line_number);
    }
    if let Some(id) = record.strip_prefix("label.") {
        return records
            .labels
            .iter()
            .find(|label| label.id == id)
            .map(|label| label.line_number);
    }
    let id = record.strip_prefix("folder.")?;
    records
        .folders
        .iter()
        .find(|folder| folder.id == id)
        .map(|folder| folder.line_number)
}
