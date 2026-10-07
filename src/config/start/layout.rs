//! The effective Start layout: pages in order, each with its folders and tiles
//! in order, plus what has no record. The truth is `parent` and `order`: per
//! parent, records sort by `order`, and ties and absent orders by their place
//! in the file, absent after present. The `config.ini` launchers no tile names
//! join the end of the first page as locked tiles, and a file with no layout
//! at all shows the seed. Nothing here is ever written back.

// -- Crate Imports --
use super::StartRecords;
use super::command::{last_part, url_host};
use super::layout_records::{TileParent, TileRecord};
use super::seed::seed_tiles;
use super::size::TileSize;
use super::target::TileTarget;
use crate::config::config_file::LauncherEntry;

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
}

/// One slot on a page.
#[derive(Clone, Debug, PartialEq)]
pub enum StartItem {
    Tile(StartTile),
    Folder {
        name: String,
        size: TileSize,
        tiles: Vec<StartTile>,
    },
}

impl StartItem {
    pub fn size(&self) -> TileSize {
        match self {
            StartItem::Tile(tile) => tile.size,
            StartItem::Folder { size, .. } => *size,
        }
    }
}

/// One page.
#[derive(Clone, Debug, PartialEq)]
pub struct StartPage {
    pub name: Option<String>,
    pub items: Vec<StartItem>,
}

/// Every page, in order. There is always at least one.
#[derive(Clone, Debug, PartialEq)]
pub struct StartLayout {
    pub pages: Vec<StartPage>,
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
                items: page_items(records, &page.id, launchers),
            })
            .collect()
    } else {
        vec![StartPage {
            name: None,
            items: seed_tiles().into_iter().map(StartItem::Tile).collect(),
        }]
    };
    if pages.is_empty() {
        pages.push(StartPage {
            name: None,
            items: Vec::new(),
        });
    }
    let named_launchers: Vec<&str> = records
        .tiles
        .iter()
        .filter_map(|tile| match &tile.target {
            Some(TileTarget::Launcher(section)) => Some(section.as_str()),
            _ => None,
        })
        .collect();
    for launcher in launchers {
        let named = named_launchers
            .iter()
            .any(|section| same_launcher(section, &launcher.section_name));
        if !named {
            pages[0]
                .items
                .push(StartItem::Tile(launcher_tile(launcher, TileSize::Medium)));
        }
    }
    StartLayout { pages }
}

/// The items of one page: its folders and tiles, merged in order.
fn page_items(
    records: &StartRecords,
    page_id: &str,
    launchers: &[LauncherEntry],
) -> Vec<StartItem> {
    enum Slot<'a> {
        Folder(&'a super::layout_records::FolderRecord),
        Tile(&'a TileRecord),
    }
    let mut slots: Vec<(Option<u32>, usize, Slot<'_>)> = Vec::new();
    for folder in records
        .folders
        .iter()
        .filter(|folder| folder.page == page_id)
    {
        slots.push((folder.order, folder.line_number, Slot::Folder(folder)));
    }
    for tile in records
        .tiles
        .iter()
        .filter(|tile| tile.parent == TileParent::Page(page_id.to_owned()))
    {
        slots.push((tile.order, tile.line_number, Slot::Tile(tile)));
    }
    slots
        .sort_by_key(|(order, line_number, _)| (order.is_none(), order.unwrap_or(0), *line_number));
    slots
        .into_iter()
        .filter_map(|(_, _, slot)| match slot {
            Slot::Tile(tile) => resolve_tile(records, tile, launchers).map(StartItem::Tile),
            Slot::Folder(folder) => {
                let mut tiles: Vec<&TileRecord> = records
                    .tiles
                    .iter()
                    .filter(|tile| tile.parent == TileParent::Folder(folder.id.clone()))
                    .collect();
                tiles.sort_by_key(|tile| {
                    (
                        tile.order.is_none(),
                        tile.order.unwrap_or(0),
                        tile.line_number,
                    )
                });
                Some(StartItem::Folder {
                    name: folder.name.clone().unwrap_or_else(|| "Folder".to_owned()),
                    size: folder.size,
                    // Inside a folder every tile is medium.
                    tiles: tiles
                        .into_iter()
                        .filter_map(|tile| resolve_tile(records, tile, launchers))
                        .map(|tile| StartTile {
                            size: TileSize::Medium,
                            ..tile
                        })
                        .collect(),
                })
            }
        })
        .collect()
}

/// Records sorted by `order`, then by their place in the file.
fn in_order<Record>(records: &[Record], order: impl Fn(&Record) -> Option<u32>) -> Vec<&Record> {
    let mut indexed: Vec<(usize, &Record)> = records.iter().enumerate().collect();
    indexed.sort_by_key(|(index, record)| {
        let order = order(record);
        (order.is_none(), order.unwrap_or(0), *index)
    });
    indexed.into_iter().map(|(_, record)| record).collect()
}

/// A tile as shown, or `None` for a launcher tile whose launcher is gone: its
/// record stays, so adding the launcher back restores its place.
fn resolve_tile(
    records: &StartRecords,
    tile: &TileRecord,
    launchers: &[LauncherEntry],
) -> Option<StartTile> {
    let unavailable = |label: String| StartTile {
        size: tile.size,
        label,
        target: None,
        locked: false,
    };
    let Some(target) = &tile.target else {
        return Some(unavailable(
            tile.label
                .clone()
                .unwrap_or_else(|| "Unavailable".to_owned()),
        ));
    };
    let label = |derived: String| tile.label.clone().unwrap_or(derived);
    let resolved = match target {
        TileTarget::Launcher(section) => {
            let launcher = launchers
                .iter()
                .find(|launcher| same_launcher(&launcher.section_name, section))?;
            return Some(launcher_tile(launcher, tile.size));
        }
        TileTarget::Command(id) => {
            match records.commands.iter().find(|command| &command.id == id) {
                Some(command) => (label(command.name.clone()), true),
                None => (label("Unavailable".to_owned()), false),
            }
        }
        TileTarget::Routine(id) => {
            match records.routines.iter().find(|routine| &routine.id == id) {
                Some(routine) => (label(routine.name.clone()), routine.usable),
                None => (label("Unavailable".to_owned()), false),
            }
        }
        TileTarget::Builtin(name) => match builtin_label(name) {
            Some(builtin) => (label(builtin.to_owned()), true),
            None => (label(name.clone()), false),
        },
        TileTarget::App(parsing_name) => (label(app_label(parsing_name)), true),
        TileTarget::Path(path) => (label(last_part(path)), true),
        TileTarget::Url(url) => (label(url_host(url)), true),
    };
    match resolved {
        (label, true) => Some(StartTile {
            size: tile.size,
            label,
            target: Some(target.clone()),
            locked: false,
        }),
        (label, false) => Some(unavailable(label)),
    }
}

/// The launcher a tile names by its section, if `config.ini` still has it.
pub fn launcher_named<'a>(
    launchers: &'a [LauncherEntry],
    section: &str,
) -> Option<&'a LauncherEntry> {
    launchers
        .iter()
        .find(|launcher| same_launcher(&launcher.section_name, section))
}

/// Whether two launcher section names are the same launcher.
fn same_launcher(first: &str, second: &str) -> bool {
    first.to_lowercase() == second.to_lowercase()
}

/// A launcher's locked tile.
fn launcher_tile(launcher: &LauncherEntry, size: TileSize) -> StartTile {
    StartTile {
        size,
        label: launcher.label.clone(),
        target: Some(TileTarget::Launcher(launcher.section_name.to_lowercase())),
        locked: true,
    }
}

/// The label of a Hexway action this build knows.
pub(in crate::config) fn builtin_label(name: &str) -> Option<&'static str> {
    match name {
        "lock" => Some("Lock"),
        "show_desktop" => Some("Show desktop"),
        "snip" => Some("Snip"),
        "settings" => Some("Settings"),
        "hexway_config" => Some("Hexway Config"),
        _ => None,
    }
}

/// A readable name for an app with no label: the shortcut's name for a
/// known-folder path, the package's last name part for an AUMID.
fn app_label(parsing_name: &str) -> String {
    if parsing_name.contains(['\\', '/']) {
        let file = last_part(parsing_name);
        return file
            .strip_suffix(".lnk")
            .map_or(file.clone(), str::to_owned);
    }
    let package = parsing_name.split('!').next().unwrap_or(parsing_name);
    let family = package.split('_').next().unwrap_or(package);
    family.rsplit('.').next().unwrap_or(family).to_owned()
}
