//! The first-run seed: what Start shows when `settings.ini` holds no layout.
//! It is never written; the first layout edit stores where each tile is,
//! never a name. While it is the seed its tiles show the names Hexway words
//! for them, in the language active when drawn; once stored, a tile with no
//! label of its own shows its app's name, as any pinned app does. The candidates are filtered by the installed
//! apps once the app list is known; until then the seed holds only what every
//! Windows desktop has: Files, the Settings app, and Hexway's own settings.

// -- Crate Imports --
use super::appearance::TileAppearance;
use super::default_name::DefaultName;
use super::layout::StartTile;
use super::size::TileSize;
use super::target::TileTarget;

/// The AppsFolder parsing names of the apps every Windows desktop has.
const FILES_APP: &str = "Microsoft.Windows.Explorer";
const SETTINGS_APP: &str =
    "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";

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
    vec![
        tile(
            TileTarget::App(FILES_APP.to_owned()),
            DefaultName::SeedFiles,
        ),
        tile(
            TileTarget::App(SETTINGS_APP.to_owned()),
            DefaultName::SeedSettings,
        ),
        tile(
            TileTarget::Builtin(hexway_settings.clone()),
            DefaultName::Builtin(hexway_settings),
        ),
    ]
}
