//! The effective Start layout: pages in order, each with its folders and tiles
//! in order, plus what has no record. The truth is `parent` and `order`: per
//! parent, records sort by `order`, and ties and absent orders by their place
//! in the file, absent after present. The `config.ini` launchers no tile names
//! join the end of the first page as locked tiles, and a file with no layout
//! at all shows the seed. Every shown item names the record it comes from, or
//! none for what has no record yet. Nothing here is ever written back.

// -- Crate Imports --
use super::StartRecords;
use super::appearance::TileAppearance;
use super::default_name::DefaultName;
use super::layout_records::{FolderRecord, TileParent, TileRecord};
use super::seed::seed_tiles;
use super::size::TileSize;
use super::target::TileTarget;
use super::tile_resolve::{launcher_tile, same_launcher, tile_slot};
use crate::config::config_file::LauncherEntry;

pub use super::tile_resolve::launcher_named;

// ##########
// # Layout #
// ##########

/// One tile as Start shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct StartTile {
    pub size: TileSize,
    pub label: String,
    /// What it opens; `None` shows the tile as unavailable.
    pub target: Option<TileTarget>,
    /// A `config.ini` launcher's tile: `config.ini` owns its label and target.
    pub locked: bool,
    /// The record it comes from (`tile.<id>`), or `None` for a tile with no
    /// record yet: the seed's, or a launcher's no tile names.
    pub record: Option<String>,
    /// An app tile with no label of its own: Start shows the app's name once
    /// the installed apps are listed.
    pub label_from_app: bool,
    /// A name Hexway words itself, shown in place of `label` in the language
    /// active then.
    pub default_name: Option<DefaultName>,
    /// The program an app tile's shortcut pointed at, opened when the app
    /// itself is gone.
    pub target_path: Option<String>,
    /// Its own icon, picture or plate, if its record sets one.
    pub appearance: TileAppearance,
}

/// One slot on a page.
#[derive(Clone, Debug, PartialEq)]
pub enum StartItem {
    Tile(StartTile),
    Folder {
        /// Its own name; empty for a folder with none, which shows the name
        /// Hexway words for it.
        name: String,
        size: TileSize,
        tiles: Vec<StartTile>,
        /// Its record, `folder.<id>`.
        record: String,
    },
}

impl StartItem {
    pub fn size(&self) -> TileSize {
        match self {
            StartItem::Tile(tile) => tile.size,
            StartItem::Folder { size, .. } => *size,
        }
    }

    /// The record the item comes from, if it has one.
    pub fn record(&self) -> Option<&str> {
        match self {
            StartItem::Tile(tile) => tile.record.as_deref(),
            StartItem::Folder { record, .. } => Some(record),
        }
    }
}

/// One page.
#[derive(Clone, Debug, PartialEq)]
pub struct StartPage {
    pub name: Option<String>,
    pub items: Vec<StartItem>,
    /// Its record, `page.<id>`, or `None` for the seed's page and the empty
    /// page shown when no page can be read.
    pub record: Option<String>,
}

/// Every page, in order. There is always at least one.
#[derive(Clone, Debug, PartialEq)]
pub struct StartLayout {
    pub pages: Vec<StartPage>,
}

/// One child of a page or folder as its records place it: shown, or a tile
/// whose `config.ini` launcher is gone, kept in place for when it returns.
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

// ###########
// # Resolve #
// ###########

/// The layout `records` and the `config.ini` launchers make.
pub fn resolve_start_layout(records: &StartRecords, launchers: &[LauncherEntry]) -> StartLayout {
    let mut pages: Vec<StartPage> = if records.has_layout {
        in_order(&records.pages, |page| page.order)
            .into_iter()
            .map(|page| StartPage {
                name: page.name.clone(),
                items: page_slots(records, &page.id, launchers)
                    .into_iter()
                    .filter_map(Slot::shown)
                    .collect(),
                record: Some(format!("page.{}", page.id)),
            })
            .collect()
    } else {
        vec![StartPage {
            name: None,
            items: seed_tiles().into_iter().map(StartItem::Tile).collect(),
            record: None,
        }]
    };
    if pages.is_empty() {
        pages.push(StartPage {
            name: None,
            items: Vec::new(),
            record: None,
        });
    }
    for launcher in unnamed_launchers(records, launchers) {
        pages[0].items.push(StartItem::Tile(launcher_tile(
            launcher,
            TileSize::Medium,
            None,
        )));
    }
    StartLayout { pages }
}

/// The launchers no tile record names, in `config.ini` order: they show as
/// tiles with no record at the end of the first page.
pub(in crate::config) fn unnamed_launchers<'a>(
    records: &StartRecords,
    launchers: &'a [LauncherEntry],
) -> Vec<&'a LauncherEntry> {
    let named: Vec<&str> = records
        .tiles
        .iter()
        .filter_map(|tile| match &tile.target {
            Some(TileTarget::Launcher(section)) => Some(section.as_str()),
            _ => None,
        })
        .collect();
    launchers
        .iter()
        .filter(|launcher| {
            !named
                .iter()
                .any(|section| same_launcher(section, &launcher.section_name))
        })
        .collect()
}

/// The children of one page: its folders and tiles, merged in order.
pub(in crate::config) fn page_slots(
    records: &StartRecords,
    page_id: &str,
    launchers: &[LauncherEntry],
) -> Vec<Slot<StartItem>> {
    enum Child<'a> {
        Folder(&'a FolderRecord),
        Tile(&'a TileRecord),
    }
    let mut children: Vec<(Option<u32>, usize, Child<'_>)> = Vec::new();
    for folder in records
        .folders
        .iter()
        .filter(|folder| folder.page == page_id)
    {
        children.push((folder.order, folder.line_number, Child::Folder(folder)));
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
            Child::Tile(tile) => tile_slot(records, tile, launchers).map(StartItem::Tile),
            Child::Folder(folder) => Slot::Shown(StartItem::Folder {
                name: folder.name.clone().unwrap_or_default(),
                size: folder.size,
                tiles: folder_slots(records, &folder.id, launchers)
                    .into_iter()
                    .filter_map(Slot::shown)
                    .collect(),
                record: format!("folder.{}", folder.id),
            }),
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
