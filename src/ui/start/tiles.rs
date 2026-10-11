//! What a tile shows and does, apart from how it is drawn: its glyph (icons
//! from the app list arrive with it; until then an app shows its initial), the
//! line under its name on a wide tile, what activating it runs, and the paths
//! worth probing.

// -- Crate Imports --
use super::apps::AppList;
use super::flow::{Placed, flow, footprints};
use super::start_copy::{
    DRIVE_UNAVAILABLE, LINE_ACTION, LINE_COMMAND, LINE_LAUNCHER, LINE_ROUTINE, NOT_FOUND,
    NOT_INSTALLED, OPENS, UNAVAILABLE,
};
use super::{Start, StartAction, StartOutcome, StartRun, TileStatus};
use crate::config::{StartItem, StartLayout, StartPage, StartTile, TileTarget};
use crate::locale::{Catalog, TextKey};
use crate::render::{Glyph, LogicalRect};
use crate::ui::copy::{default_name, folder_name, upper_letter};
use crate::ui::glyphs::glyph_set;
use crate::ui::widget::QuickAction;

/// What stands in a tile's icon box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TileGlyph {
    /// An app's initial on a plate.
    Letter(char),
    /// Two letters the person chose for an app.
    Pair(char, char),
    Glyph(&'static Glyph),
}

/// The glyph a tile shows.
pub(super) fn tile_glyph(tile: &StartTile) -> TileGlyph {
    let builtin = |name: &str| match name {
        "lock" => Some(&glyph_set::LOCK),
        "show_desktop" => Some(&glyph_set::DESKTOP),
        "snip" => Some(&glyph_set::SNIP),
        "settings" => Some(&glyph_set::SETTINGS),
        "hexway_config" => Some(&glyph_set::PAGE),
        "hexway_settings" => Some(&crate::ui::glyphs::glyph_settings::HEXWAY),
        _ => None,
    };
    match &tile.target {
        Some(TileTarget::Url(_)) => TileGlyph::Glyph(&glyph_set::GLOBE),
        Some(TileTarget::Command(_)) => TileGlyph::Glyph(&glyph_set::BOLT),
        Some(TileTarget::Routine(_)) => TileGlyph::Glyph(&glyph_set::SEQUENCE),
        Some(TileTarget::Builtin(name)) => {
            builtin(name).map_or(letter_of(&tile.label), TileGlyph::Glyph)
        }
        _ => letter_of(&tile.label),
    }
}

fn letter_of(label: &str) -> TileGlyph {
    let letter = label
        .chars()
        .find(|character| character.is_alphanumeric())
        .map_or('?', upper_letter);
    TileGlyph::Letter(letter)
}

/// The line a wide tile shows under its name.
pub(super) fn tile_line(tile: &StartTile, catalog: &Catalog) -> String {
    let text = |key| catalog.text(key).to_owned();
    match &tile.target {
        Some(TileTarget::Path(path)) => catalog.fill(OPENS, [path]),
        Some(TileTarget::Url(url)) => catalog.fill(OPENS, [url]),
        Some(TileTarget::Builtin(_)) => text(LINE_ACTION),
        Some(TileTarget::Launcher(_)) => text(LINE_LAUNCHER),
        Some(TileTarget::Command(_)) => text(LINE_COMMAND),
        Some(TileTarget::Routine(_)) => text(LINE_ROUTINE),
        Some(TileTarget::App(_)) => String::new(),
        None => text(UNAVAILABLE),
    }
}

/// Give each tile and folder whose name Hexway words that name in
/// `catalog`'s language.
pub(super) fn name_worded_items(layout: &mut StartLayout, catalog: &Catalog) {
    let mut name = |tile: &mut StartTile| {
        if let Some(default) = &tile.default_name {
            tile.label = default_name(default, catalog);
        }
    };
    for item in layout
        .pages
        .iter_mut()
        .flat_map(|page| page.items.iter_mut())
    {
        match item {
            StartItem::Tile(tile) => name(tile),
            StartItem::Folder {
                name: folder,
                tiles,
                ..
            } => {
                if folder.is_empty() {
                    *folder = folder_name(folder, catalog);
                }
                tiles.iter_mut().for_each(&mut name);
            }
        }
    }
}

/// Why a tile cannot open, or `None`.
pub(super) fn tile_problem(
    tile: &StartTile,
    statuses: &[(String, TileStatus)],
    apps: &AppList,
) -> Option<TextKey> {
    match &tile.target {
        None => Some(UNAVAILABLE),
        // Only a complete list may say an app is gone; the program its tile
        // was pinned from, when the tile knows it, opens until that is gone too.
        Some(TileTarget::App(name)) if apps.known && !installed(apps, name) => {
            let program_found = tile.target_path.as_ref().is_some_and(|path| {
                !statuses
                    .iter()
                    .any(|(probed, _)| probed.eq_ignore_ascii_case(path))
            });
            (!program_found).then_some(NOT_INSTALLED)
        }
        Some(TileTarget::Path(path)) => {
            statuses
                .iter()
                .find(|(probed, _)| probed == path)
                .map(|(_, status)| match status {
                    TileStatus::Missing => NOT_FOUND,
                    TileStatus::DriveUnavailable => DRIVE_UNAVAILABLE,
                })
        }
        Some(_) => None,
    }
}

impl Start {
    /// What activating `tile` does, wherever it sits, on the page or in a
    /// folder: a quick command or a routine runs as its record says, a search
    /// typing its query here; an app that is gone opens the program its tile
    /// was pinned from, when the tile knows it; anything else opens or runs
    /// as the tile says. Every tile is activated here, so no container can
    /// treat one differently.
    pub(super) fn activate_tile(&mut self, tile: &StartTile) -> StartOutcome {
        let action = match &tile.target {
            Some(target @ (TileTarget::Command(_) | TileTarget::Routine(_))) => {
                return self.run_command(target);
            }
            None => StartAction::None,
            Some(TileTarget::App(name)) if self.apps.known && !installed(&self.apps, name) => {
                match &tile.target_path {
                    Some(path) => StartAction::Run(StartRun::Open {
                        target: TileTarget::Path(path.clone()),
                        label: tile.label.clone(),
                        record: tile.record.clone(),
                    }),
                    None => StartAction::None,
                }
            }
            Some(TileTarget::Builtin(name)) => match builtin_action(name) {
                Some(action) => StartAction::Run(StartRun::Quick(action)),
                None => StartAction::None,
            },
            Some(target) => StartAction::Run(StartRun::Open {
                target: target.clone(),
                label: tile.label.clone(),
                record: tile.record.clone(),
            }),
        };
        StartOutcome::action(action)
    }
}

/// The action a builtin tile names.
fn builtin_action(name: &str) -> Option<QuickAction> {
    match name {
        "lock" => Some(QuickAction::Lock),
        "show_desktop" => Some(QuickAction::ShowDesktop),
        "snip" => Some(QuickAction::Snip),
        "settings" => Some(QuickAction::OpenSettings),
        "hexway_config" => Some(QuickAction::OpenHexwayConfig),
        "hexway_settings" => Some(QuickAction::OpenHexwaySettings),
        _ => None,
    }
}

/// Whether the app list holds the app with `parsing_name`.
fn installed(apps: &AppList, parsing_name: &str) -> bool {
    apps.apps
        .iter()
        .any(|app| app.parsing_name.eq_ignore_ascii_case(parsing_name))
}

/// Every path a tile opens, once, for probing: a path tile's, and the program
/// an app tile was pinned from.
pub(super) fn paths_of(layout: &StartLayout) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for page in &layout.pages {
        for item in &page.items {
            let tiles: Vec<&StartTile> = match item {
                StartItem::Tile(tile) => vec![tile],
                StartItem::Folder { tiles, .. } => tiles.iter().collect(),
            };
            for tile in tiles {
                let path = match (&tile.target, &tile.target_path) {
                    (Some(TileTarget::Path(path)), _) => path,
                    (Some(TileTarget::App(_)), Some(path)) => path,
                    _ => continue,
                };
                if !paths.contains(path) {
                    paths.push(path.clone());
                }
            }
        }
    }
    paths
}

/// A tile's box in DIPs, width by height.
pub(super) fn box_size(size: crate::config::TileSize) -> (f32, f32) {
    let (columns, rows) = size.cells();
    let side =
        |cells: u32| cells as f32 * super::flow::PITCH - (super::flow::PITCH - super::flow::CELL);
    (side(columns), side(rows))
}

/// The icon side a lifted tile of `size` shows over a merge target, where it
/// is drawn at half size, icon only.
pub(super) fn merging_icon_side(size: crate::config::TileSize) -> f32 {
    let (width, height) = box_size(size);
    (width.min(height) / 4.0).round().max(12.0)
}

/// A page's placements, in its items' order: the cells the layout gives
/// them, or the ordered flow for a page made without its cells.
pub(super) fn placements(page: &StartPage) -> Vec<Placed> {
    if page.cells.len() == page.items.len() {
        return page.cells.iter().copied().map(Placed::from).collect();
    }
    flow(
        &footprints(page.items.iter().map(StartItem::size)),
        super::flow::COLUMNS,
    )
}

/// Whether a placement is drawn in `body`: its top lies inside the grid. A
/// tile below the last row is not on screen.
pub(super) fn is_shown(placed: Placed, body: LogicalRect) -> bool {
    placed.bounds(body.left, body.top).top < body.bottom
}
