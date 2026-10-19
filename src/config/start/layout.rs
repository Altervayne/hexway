//! The effective Start layout: pages in order, each with its groups (folders
//! on disk), labels and tiles in order and the cell each sits at, plus what
//! has no record. The truth is
//! `parent` and `order`: per parent, records sort by `order`, and ties and
//! absent orders by their place in the file, absent after present; a page's
//! cells come from its records' `col` and `row` (`grid`), or from the ordered
//! flow on a page that names none, and a tile with no room on its page shows
//! on a later one, never out of sight (`grid_pages`). The `config.ini`
//! launchers no tile names join the first page as locked tiles, and a file
//! with no layout at all shows the seed. Every shown item names the record it comes from, or none
//! for what has no record yet. Nothing here is ever written back.

// -- Crate Imports --
use super::StartRecords;
use super::appearance::TileAppearance;
use super::default_name::DefaultName;
use super::flow::CellPlacement;
use super::footprint::Footprint;
use super::grid::{Anchor, Wanted};
use super::grid_pages::{distribute, resolve_pages};
pub use super::label::StartLabel;
use super::seed::seed_tiles;
use super::size::TileSize;
use super::target::TileTarget;
use super::tile_resolve::{launcher_tile, same_launcher};
use crate::config::config_file::LauncherEntry;

pub(in crate::config) use super::layout_slots::{folder_slots, in_order, page_slots};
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
    /// A group of tiles (`folder.<id>` on disk).
    Folder {
        /// Its own name; empty for a folder with none, which shows the name
        /// Hexway words for it.
        name: String,
        size: Footprint,
        tiles: Vec<StartTile>,
        /// How many more tiles it holds that do not show.
        hidden: usize,
        /// Its record, `folder.<id>`.
        record: String,
    },
    Label(StartLabel),
}

impl StartItem {
    /// The cells it takes on its page.
    pub fn footprint(&self) -> Footprint {
        match self {
            StartItem::Tile(tile) => tile.size.footprint(),
            StartItem::Folder { size, .. } => *size,
            StartItem::Label(label) => label.size,
        }
    }

    /// The tile size its face draws at: a footprint no size has draws as the
    /// largest size inside it.
    pub fn size(&self) -> TileSize {
        match self {
            StartItem::Tile(tile) => tile.size,
            item => TileSize::within(item.footprint()),
        }
    }

    /// The record the item comes from, if it has one.
    pub fn record(&self) -> Option<&str> {
        match self {
            StartItem::Tile(tile) => tile.record.as_deref(),
            StartItem::Folder { record, .. } => Some(record),
            StartItem::Label(label) => Some(&label.record),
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
    /// Where each item sits, in the items' order, always on the grid.
    pub cells: Vec<CellPlacement>,
}

impl StartPage {
    /// A page of `items` in the ordered flow, as one naming no cell shows.
    #[cfg(test)]
    pub fn flowing(
        name: Option<String>,
        items: Vec<StartItem>,
        record: Option<String>,
    ) -> StartPage {
        let footprints: Vec<(u32, u32)> = items.iter().map(|item| item.footprint().cells()).collect();
        let cells = super::flow::flow_cells(&footprints, super::flow::GRID_COLUMNS);
        StartPage {
            name,
            items,
            record,
            cells,
        }
    }
}

/// What reading the layout had to move: tiles off a cell they named, and
/// tiles with no room on their page, shown on a later one (the first such
/// page by its place). Nothing is written until the next edit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutNotice {
    pub moved: usize,
    pub spilled: usize,
    pub landed_on: Option<usize>,
}

/// Every page, in order. There is always at least one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StartLayout {
    pub pages: Vec<StartPage>,
    pub notice: LayoutNotice,
    /// The person's icons for apps, for what shows an app outside a tile.
    pub app_icons: Vec<super::AppIcon>,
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

/// A page's name, its items with the cells their records name, and its record.
pub(super) type PageParts = (
    Option<String>,
    Vec<(StartItem, Option<Anchor>)>,
    Option<String>,
);

/// The layout `records` and the `config.ini` launchers make.
pub fn resolve_start_layout(records: &StartRecords, launchers: &[LauncherEntry]) -> StartLayout {
    let pages = shown_pages(records, launchers);
    let cells = resolve_pages(&page_wants(&pages));
    let mut named: Vec<(Option<String>, Option<String>)> = Vec::with_capacity(cells.pages);
    let mut items: Vec<Vec<StartItem>> = Vec::with_capacity(pages.len());
    for (name, page_items, record) in pages {
        named.push((name, record));
        items.push(page_items.into_iter().map(|(item, _)| item).collect());
    }
    named.resize(cells.pages, (None, None));
    let pages = distribute(items, &cells)
        .into_iter()
        .zip(named)
        .map(|(placed, (name, record))| {
            let (items, cells) = placed.into_iter().unzip();
            StartPage {
                name,
                items,
                record,
                cells,
            }
        })
        .collect();
    StartLayout {
        pages,
        notice: LayoutNotice {
            moved: cells.moved.len(),
            spilled: cells.spilled.len(),
            landed_on: cells.first_landing(),
        },
        app_icons: records.app_icons.clone(),
    }
}

/// Every page and the items it shows, before any is placed: the unnamed
/// launchers join the first page, and a file with no layout shows the seed.
pub(super) fn shown_pages(records: &StartRecords, launchers: &[LauncherEntry]) -> Vec<PageParts> {
    let mut pages: Vec<PageParts> = if records.has_layout {
        in_order(&records.pages, |page| page.order)
            .into_iter()
            .map(|page| {
                let items = page_slots(records, &page.id, launchers)
                    .into_iter()
                    .filter_map(|(slot, cell)| slot.shown().map(|item| (item, cell)))
                    .collect();
                (page.name.clone(), items, Some(format!("page.{}", page.id)))
            })
            .collect()
    } else {
        let seed = seed_tiles()
            .into_iter()
            .map(|tile| (StartItem::Tile(tile), None));
        vec![(None, seed.collect(), None)]
    };
    if pages.is_empty() {
        pages.push((None, Vec::new(), None));
    }
    for launcher in unnamed_launchers(records, launchers) {
        let tile = launcher_tile(launcher, TileSize::Medium, None);
        pages[0].1.push((StartItem::Tile(tile), None));
    }
    pages
}

/// Where each item of `pages` wants to be: its size and cell, a locked
/// launcher tile giving way to the person's own.
pub(super) fn page_wants(pages: &[PageParts]) -> Vec<Vec<Wanted>> {
    pages
        .iter()
        .map(|(_, items, _)| {
            items
                .iter()
                .map(|(item, cell)| Wanted {
                    footprint: item.footprint(),
                    cell: *cell,
                    yields: matches!(item, StartItem::Tile(tile) if tile.locked),
                })
                .collect()
        })
        .collect()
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
