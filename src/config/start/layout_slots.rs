//! The children of a page, a tab or a folder as their records place them:
//! per parent, records sort by `order`, and ties and absent orders by their
//! place in the file, absent after present. The children of a page or a tab
//! carry the cell their records name; a folder's tiles all show as medium. A
//! page's tab panels show their tabs as their records place them
//! (`panel_slots`), and what a tab has no room for joins the page after its
//! own children, so nothing in a tab is ever out of sight.

// -- Crate Imports --
use super::StartRecords;
use super::grid::Anchor;
use super::label::LabelRecord;
use super::layout_records::{FolderRecord, TileParent, TileRecord};
use super::panel::{ContainerRecord, StartPanel, StartTab};
use super::panel_slots::panel_tabs;
use super::size::TileSize;
use super::tile_resolve::tile_slot;
use crate::config::config_file::LauncherEntry;

use super::layout::{StartItem, StartLabel, StartTile};

/// One child of a page, a tab or a folder as its records place it: shown,
/// or a tile whose `config.ini` launcher is gone, kept in place for when it
/// returns.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::config) enum Slot<Item> {
    Shown(Item),
    Hidden { record: String },
}

impl<Item> Slot<Item> {
    pub(in crate::config) fn map<Other>(self, change: impl FnOnce(Item) -> Other) -> Slot<Other> {
        match self {
            Slot::Shown(item) => Slot::Shown(change(item)),
            Slot::Hidden { record } => Slot::Hidden { record },
        }
    }

    pub(in crate::config) fn shown(self) -> Option<Item> {
        match self {
            Slot::Shown(item) => Some(item),
            Slot::Hidden { .. } => None,
        }
    }
}

/// The children of one page: its folders, labels, tiles and tab panels,
/// merged in order, each with the cell its record names; then, with no
/// cell, what its panels' tabs had no room for.
pub(in crate::config) fn page_slots(
    records: &StartRecords,
    page_id: &str,
    launchers: &[LauncherEntry],
) -> Vec<(Slot<StartItem>, Option<Anchor>)> {
    let parent = TileParent::Page(page_id.to_owned());
    let mut evicted = Vec::new();
    let mut slots = grid_slots(records, &parent, launchers, &mut evicted);
    slots.extend(evicted.into_iter().map(|item| (Slot::Shown(item), None)));
    slots
}

/// The children of one page or tab, merged in order, each with the cell
/// its record names; what a page's panels have no room for goes to
/// `evicted`.
pub(in crate::config) fn grid_slots(
    records: &StartRecords,
    parent: &TileParent,
    launchers: &[LauncherEntry],
    evicted: &mut Vec<StartItem>,
) -> Vec<(Slot<StartItem>, Option<Anchor>)> {
    enum Child<'a> {
        Folder(&'a FolderRecord),
        Tile(&'a TileRecord),
        Label(&'a LabelRecord),
        Panel(&'a ContainerRecord),
    }
    let mut children: Vec<(Option<u32>, usize, Child<'_>)> = Vec::new();
    for folder in records.folders.iter().filter(|folder| folder.parent == *parent) {
        children.push((folder.order, folder.line_number, Child::Folder(folder)));
    }
    for label in records.labels.iter().filter(|label| label.parent == *parent) {
        children.push((label.order, label.line_number, Child::Label(label)));
    }
    for tile in records.tiles.iter().filter(|tile| tile.parent == *parent) {
        children.push((tile.order, tile.line_number, Child::Tile(tile)));
    }
    if let TileParent::Page(page_id) = parent {
        for container in records.containers.iter().filter(|container| container.page == *page_id) {
            children.push((container.order, container.line_number, Child::Panel(container)));
        }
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
            Child::Panel(container) => {
                let (tabs, left) = panel_tabs(records, container, launchers);
                evicted.extend(left.into_iter().filter_map(Slot::shown));
                let tabs = tabs
                    .into_iter()
                    .map(|tab| {
                        let (items, cells) = tab
                            .slots
                            .into_iter()
                            .filter_map(|(slot, cell)| Some((slot.shown()?, cell?)))
                            .unzip();
                        StartTab {
                            name: tab.record.as_ref().and_then(|record| record.name.clone()).unwrap_or_default(),
                            record: tab.record.map(|record| format!("tab.{}", record.id)),
                            items,
                            cells,
                        }
                    })
                    .collect();
                let panel = StartPanel {
                    size: container.size,
                    tabs,
                    record: format!("container.{}", container.id),
                };
                (Slot::Shown(StartItem::Panel(panel)), container.cell)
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
