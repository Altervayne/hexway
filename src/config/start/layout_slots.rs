//! The children of a page or a folder as their records place them: per
//! parent, records sort by `order`, and ties and absent orders by their place
//! in the file, absent after present. A page's children carry the cell their
//! records name; a folder's tiles all show as medium.

// -- Crate Imports --
use super::StartRecords;
use super::grid::Anchor;
use super::label::LabelRecord;
use super::layout::{Slot, StartItem, StartLabel, StartTile};
use super::layout_records::{FolderRecord, TileParent, TileRecord};
use super::size::TileSize;
use super::tile_resolve::tile_slot;
use crate::config::config_file::LauncherEntry;

/// The children of one page: its folders, labels and tiles, merged in
/// order, each with the cell its record names.
pub(in crate::config) fn page_slots(
    records: &StartRecords,
    page_id: &str,
    launchers: &[LauncherEntry],
) -> Vec<(Slot<StartItem>, Option<Anchor>)> {
    enum Child<'a> {
        Folder(&'a FolderRecord),
        Tile(&'a TileRecord),
        Label(&'a LabelRecord),
    }
    let mut children: Vec<(Option<u32>, usize, Child<'_>)> = Vec::new();
    for folder in records
        .folders
        .iter()
        .filter(|folder| folder.page == page_id)
    {
        children.push((folder.order, folder.line_number, Child::Folder(folder)));
    }
    for label in records.labels.iter().filter(|label| label.page == page_id) {
        children.push((label.order, label.line_number, Child::Label(label)));
    }
    for tile in records
        .tiles
        .iter()
        .filter(|tile| tile.parent == TileParent::Page(page_id.to_owned()))
    {
        children.push((tile.order, tile.line_number, Child::Tile(tile)));
    }
    children
        .sort_by_key(|(order, line_number, _)| (order.is_none(), order.unwrap_or(0), *line_number));
    children
        .into_iter()
        .map(|(_, _, child)| match child {
            Child::Tile(tile) => (
                tile_slot(records, tile, launchers).map(StartItem::Tile),
                tile.cell,
            ),
            Child::Folder(folder) => {
                let slots = folder_slots(records, &folder.id, launchers);
                let count = slots.len();
                let tiles: Vec<StartTile> = slots.into_iter().filter_map(Slot::shown).collect();
                let item = StartItem::Folder {
                    name: folder.name.clone().unwrap_or_default(),
                    size: folder.size,
                    hidden: count - tiles.len(),
                    tiles,
                    record: format!("folder.{}", folder.id),
                };
                (Slot::Shown(item), folder.cell)
            }
            Child::Label(label) => {
                let item = StartItem::Label(StartLabel {
                    text: label.text.clone().unwrap_or_default(),
                    size: label.size,
                    align: label.align,
                    record: format!("label.{}", label.id),
                });
                (Slot::Shown(item), label.cell)
            }
        })
        .collect()
}

/// The tiles of one folder, in order. Inside a folder every tile is medium.
pub(in crate::config) fn folder_slots(
    records: &StartRecords,
    folder_id: &str,
    launchers: &[LauncherEntry],
) -> Vec<Slot<StartTile>> {
    let mut tiles: Vec<&TileRecord> = records
        .tiles
        .iter()
        .filter(|tile| tile.parent == TileParent::Folder(folder_id.to_owned()))
        .collect();
    tiles.sort_by_key(|tile| {
        (
            tile.order.is_none(),
            tile.order.unwrap_or(0),
            tile.line_number,
        )
    });
    tiles
        .into_iter()
        .map(|tile| match tile_slot(records, tile, launchers) {
            Slot::Shown(shown) => Slot::Shown(StartTile {
                size: TileSize::Medium,
                ..shown
            }),
            hidden => hidden,
        })
        .collect()
}

/// Records sorted by `order`, then by their place in the file.
pub(in crate::config) fn in_order<Record>(
    records: &[Record],
    order: impl Fn(&Record) -> Option<u32>,
) -> Vec<&Record> {
    let mut indexed: Vec<(usize, &Record)> = records.iter().enumerate().collect();
    indexed.sort_by_key(|(index, record)| {
        let order = order(record);
        (order.is_none(), order.unwrap_or(0), *index)
    });
    indexed.into_iter().map(|(_, record)| record).collect()
}
