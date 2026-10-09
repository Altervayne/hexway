//! One tile record as Start shows it: its label (its own, or one derived from
//! what it opens), its target, whether `config.ini` owns it, and the record it
//! comes from. A tile whose target cannot be read keeps its slot as
//! unavailable; a launcher tile whose launcher is gone is hidden in place.

// -- Crate Imports --
use super::StartRecords;
use super::appearance::TileAppearance;
use super::command::{last_part, url_host};
use super::layout::{Slot, StartTile};
use super::layout_records::TileRecord;
use super::size::TileSize;
use super::target::TileTarget;
use crate::config::config_file::LauncherEntry;

/// A tile as shown, or hidden for a launcher tile whose launcher is gone: its
/// record stays, so adding the launcher back restores its place.
pub(super) fn tile_slot(
    records: &StartRecords,
    tile: &TileRecord,
    launchers: &[LauncherEntry],
) -> Slot<StartTile> {
    let record = Some(format!("tile.{}", tile.id));
    let unavailable = |label: String| StartTile {
        size: tile.size,
        label,
        target: None,
        locked: false,
        record: record.clone(),
        label_from_app: false,
        target_path: None,
        appearance: tile.appearance.clone(),
    };
    let Some(target) = &tile.target else {
        return Slot::Shown(unavailable(
            tile.label
                .clone()
                .unwrap_or_else(|| "Unavailable".to_owned()),
        ));
    };
    let label = |derived: String| tile.label.clone().unwrap_or(derived);
    let label_from_app = tile.label.is_none() && matches!(target, TileTarget::App(_));
    let resolved = match target {
        TileTarget::Launcher(section) => {
            return match launcher_named(launchers, section) {
                Some(launcher) => Slot::Shown(StartTile {
                    appearance: tile.appearance.clone(),
                    ..launcher_tile(launcher, tile.size, record)
                }),
                None => Slot::Hidden {
                    record: format!("tile.{}", tile.id),
                },
            };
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
        (label, true) => Slot::Shown(StartTile {
            size: tile.size,
            label,
            target: Some(target.clone()),
            locked: false,
            record,
            label_from_app,
            target_path: tile.target_path.clone(),
            appearance: tile.appearance.clone(),
        }),
        (label, false) => Slot::Shown(unavailable(label)),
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
pub(super) fn same_launcher(first: &str, second: &str) -> bool {
    first.to_lowercase() == second.to_lowercase()
}

/// A launcher's locked tile.
pub(super) fn launcher_tile(
    launcher: &LauncherEntry,
    size: TileSize,
    record: Option<String>,
) -> StartTile {
    StartTile {
        size,
        label: launcher.label.clone(),
        target: Some(TileTarget::Launcher(launcher.section_name.to_lowercase())),
        locked: true,
        record,
        label_from_app: false,
        target_path: None,
        appearance: TileAppearance::default(),
    }
}

/// The label of a Hexway action this build knows.
pub(in crate::config) fn builtin_label(name: &str) -> Option<&'static str> {
    match name {
        "lock" => Some("Lock"),
        "show_desktop" => Some("Show desktop"),
        "snip" => Some("Snip"),
        "settings" => Some("Settings"),
        "hexway_config" => Some("config.ini"),
        "hexway_settings" => Some("Hexway settings"),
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
