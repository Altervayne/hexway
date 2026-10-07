//! What a tile shows and does, apart from how it is drawn: its glyph (icons
//! from the app list arrive with it; until then an app shows its initial), the
//! line under its name on a wide tile, what activating it runs, and the paths
//! worth probing.

// -- Crate Imports --
use super::flow::{Placed, flow, footprints};
use super::{StartAction, StartRun, TileStatus};
use crate::config::{StartItem, StartLayout, StartPage, StartTile, TileTarget};
use crate::render::{Glyph, LogicalRect};
use crate::ui::glyphs::glyph_set;
use crate::ui::widget::QuickAction;

/// What stands in a tile's icon box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum TileGlyph {
    /// An app's initial on a plate.
    Letter(char),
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
        .map_or('?', |character| {
            character.to_uppercase().next().unwrap_or(character)
        });
    TileGlyph::Letter(letter)
}

/// The line a wide tile shows under its name.
pub(super) fn tile_line(tile: &StartTile) -> String {
    match &tile.target {
        Some(TileTarget::Path(path)) => format!("Opens {path}"),
        Some(TileTarget::Url(url)) => format!("Opens {url}"),
        Some(TileTarget::Builtin(_)) => "Hexway action".to_owned(),
        Some(TileTarget::Launcher(_)) => "Launcher in config.ini".to_owned(),
        Some(TileTarget::Command(_)) => "Quick command".to_owned(),
        Some(TileTarget::Routine(_)) => "Routine".to_owned(),
        Some(TileTarget::App(_)) => String::new(),
        None => "Unavailable".to_owned(),
    }
}

/// The status line of a tile that cannot open, or `None`.
pub(super) fn tile_problem(
    tile: &StartTile,
    statuses: &[(String, TileStatus)],
) -> Option<&'static str> {
    match &tile.target {
        None => Some("Unavailable"),
        Some(TileTarget::Path(path)) => {
            statuses
                .iter()
                .find(|(probed, _)| probed == path)
                .map(|(_, status)| match status {
                    TileStatus::Missing => "Not found",
                    TileStatus::DriveUnavailable => "Drive not available",
                })
        }
        Some(_) => None,
    }
}

/// What activating a tile does.
pub(super) fn activate(tile: &StartTile) -> StartAction {
    match &tile.target {
        None => StartAction::None,
        Some(TileTarget::Command(_) | TileTarget::Routine(_)) => {
            StartAction::CannotRun(tile.label.clone())
        }
        Some(TileTarget::Builtin(name)) => match builtin_action(name) {
            Some(action) => StartAction::Run(StartRun::Quick(action)),
            None => StartAction::None,
        },
        Some(target) => StartAction::Run(StartRun::Open {
            target: target.clone(),
            label: tile.label.clone(),
        }),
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
        _ => None,
    }
}

/// Every path a tile opens, once, for probing.
pub(super) fn paths_of(layout: &StartLayout) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for page in &layout.pages {
        for item in &page.items {
            let tiles: Vec<&StartTile> = match item {
                StartItem::Tile(tile) => vec![tile],
                StartItem::Folder { tiles, .. } => tiles.iter().collect(),
            };
            for tile in tiles {
                if let Some(TileTarget::Path(path)) = &tile.target {
                    if !paths.contains(path) {
                        paths.push(path.clone());
                    }
                }
            }
        }
    }
    paths
}

/// A page's placements, in its items' order.
pub(super) fn placements(page: &StartPage) -> Vec<Placed> {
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
