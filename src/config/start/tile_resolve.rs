//! One tile record as Start shows it: its label (its own, or one derived from
//! what it opens), its target, whether `config.ini` owns it, and the record it
//! comes from. A tile whose target cannot be read keeps its slot as
//! unavailable; a launcher tile whose launcher is gone is hidden in place.

// -- Crate Imports --
use super::StartRecords;
use super::app_icon::with_app_icon;
use super::appearance::TileAppearance;
use super::command::{last_part, url_host};
use super::default_name::DefaultName;
use super::layout::{Slot, StartTile};
use super::layout_records::TileRecord;
use super::size::TileSize;
use super::target::TileTarget;
use crate::config::config_file::LauncherEntry;

/// A tile as shown, or hidden for a launcher tile whose launcher is gone: its
/// record stays, so adding the launcher back restores its place. A tile with
/// no label of its own takes one derived from what it opens, or a name
/// Hexway words: a built-in action's, the seed's, an unnamed routine's, or
/// the one an unavailable tile shows.
pub(super) fn tile_slot(
    records: &StartRecords,
    tile: &TileRecord,
    launchers: &[LauncherEntry],
) -> Slot<StartTile> {
    let record = Some(format!("tile.{}", tile.id));
    let shown = |name: Name, target: Option<TileTarget>, label_from_app: bool| {
        let (label, default_name) = match (&tile.label, name) {
            (Some(own), _) => (own.clone(), None),
            (None, Name::Derived(derived)) => (derived, None),
            (None, Name::Worded(default)) => (String::new(), Some(default)),
        };
        StartTile {
            size: tile.size,
            label,
            target,
            locked: false,
            record: record.clone(),
            label_from_app: label_from_app && tile.label.is_none(),
            default_name,
            target_path: tile.target_path.clone(),
            appearance: with_app_icon(&records.app_icons, &tile.appearance, tile.target.as_ref()),
        }
    };
    let unavailable = || Name::Worded(DefaultName::Unavailable);
    let Some(target) = &tile.target else {
        return Slot::Shown(shown(unavailable(), None, false));
    };
    let (name, usable, from_app) = match target {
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
                Some(command) => (Name::Derived(command.name.clone()), true, false),
                None => (unavailable(), false, false),
            }
        }
        TileTarget::Routine(id) => {
            match records.routines.iter().find(|routine| &routine.id == id) {
                Some(routine) if routine.name.is_empty() => (
                    Name::Worded(DefaultName::UnnamedRoutine),
                    routine.usable,
                    false,
                ),
                Some(routine) => (Name::Derived(routine.name.clone()), routine.usable, false),
                None => (unavailable(), false, false),
            }
        }
        TileTarget::Builtin(name) if is_builtin(name) => (
            Name::Worded(DefaultName::Builtin(name.clone())),
            true,
            false,
        ),
        TileTarget::Builtin(name) => (Name::Derived(name.clone()), false, false),
        TileTarget::App(parsing_name) => (Name::Derived(app_label(parsing_name)), true, true),
        TileTarget::Path(path) => (Name::Derived(last_part(path)), true, false),
        TileTarget::Url(url) => (Name::Derived(url_host(url)), true, false),
    };
    let target = usable.then(|| target.clone());
    Slot::Shown(shown(name, target, from_app))
}

/// A tile's name before its own label: derived from what it opens, or one
/// Hexway words.
enum Name {
    Derived(String),
    Worded(DefaultName),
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
        default_name: launcher.label.is_empty().then_some(DefaultName::SeedFiles),
        target_path: None,
        appearance: TileAppearance::default(),
    }
}

/// The `builtin:` tokens that open Hexsnap in one mode: a region, a window,
/// the screen, every screen, the text on the screen, Video.
pub const SNAP_BUILTINS: [&str; 6] =
    ["snip_region", "snip_window", "snip_screen", "snip_all_screens", "snip_text", "snip_video"];

/// Whether a tile's `builtin:` token names a Hexway action this build knows.
fn is_builtin(name: &str) -> bool {
    SNAP_BUILTINS.contains(&name)
        || matches!(
        name,
        "lock"
            | "show_desktop"
            | "snip"
            | "measure"
            | "pick_colour"
            | "settings"
            | "hexway_config"
            | "hexway_settings"
            | "task_manager"
            | "file_explorer"
            | "calculator"
            | "clipboard_history"
            | "emoji_panel"
            | "recycle_bin"
            | "run_dialog"
            | "terminal"
            | "terminal_admin"
            | "control_panel"
    )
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SNAP_BUILTINS, is_builtin};

    #[test]
    fn every_hexsnap_token_is_a_builtin_a_tile_may_name_and_an_unknown_one_is_not() {
        for token in SNAP_BUILTINS {
            assert!(is_builtin(token), "{token}");
        }
        assert!(is_builtin("snip") && !is_builtin("snip_everything"));
    }
}
