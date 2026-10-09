//! The first-run seed: what Start shows when `settings.ini` holds no layout.
//! It is never written; the first layout edit stores exactly what shows. The
//! candidates are filtered by the installed apps once the app list is known;
//! until then the seed holds only what every Windows desktop has: Files, the
//! Settings app, and Hexway's own config.

// -- Crate Imports --
use super::appearance::TileAppearance;
use super::layout::StartTile;
use super::size::TileSize;
use super::target::TileTarget;

/// The AppsFolder parsing names of the apps every Windows desktop has.
const FILES_APP: &str = "Microsoft.Windows.Explorer";
const SETTINGS_APP: &str =
    "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";

/// The seed's tiles, in order.
pub(in crate::config) fn seed_tiles() -> Vec<StartTile> {
    let tile = |label: &str, target: TileTarget| StartTile {
        size: TileSize::Medium,
        label: label.to_owned(),
        target: Some(target),
        locked: false,
        record: None,
        label_from_app: false,
        target_path: None,
        appearance: TileAppearance::default(),
    };
    vec![
        tile("Files", TileTarget::App(FILES_APP.to_owned())),
        tile("Settings", TileTarget::App(SETTINGS_APP.to_owned())),
        tile(
            "Hexway settings",
            TileTarget::Builtin("hexway_settings".to_owned()),
        ),
    ]
}
