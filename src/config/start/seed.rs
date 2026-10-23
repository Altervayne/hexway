//! The first-run seed: what Start shows when `settings.ini` holds no layout.
//! It is never written; the first layout edit stores where each tile is,
//! never a name. While it is the seed its tiles show the names Hexway words
//! for them, in the language active when drawn; once stored, a tile with no
//! label of its own shows its app's name, as any pinned app does. File
//! Explorer and Windows Settings sit in the side panel's default list, so
//! the seed holds only Hexway's own settings.

// -- Crate Imports --
use super::appearance::TileAppearance;
use super::default_name::DefaultName;
use super::layout::StartTile;
use super::size::TileSize;
use super::target::TileTarget;

/// The seed's tiles, in order.
pub(in crate::config) fn seed_tiles() -> Vec<StartTile> {
    let tile = |target: TileTarget, default_name: DefaultName| StartTile {
        size: TileSize::Medium,
        label: String::new(),
        target: Some(target),
        locked: false,
        record: None,
        label_from_app: false,
        default_name: Some(default_name),
        target_path: None,
        appearance: TileAppearance::default(),
    };
    let hexway_settings = "hexway_settings".to_owned();
    vec![tile(
        TileTarget::Builtin(hexway_settings.clone()),
        DefaultName::Builtin(hexway_settings),
    )]
}
