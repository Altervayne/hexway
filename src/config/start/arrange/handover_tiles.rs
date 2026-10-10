//! Start written exactly as it shows, as any first edit does, for an import
//! landing beside the first tiles; and the `config.ini` launchers' tiles as
//! ordinary tiles, for the handover: each launcher's tile is pointed at the
//! launcher's own target, keeps the launcher's label, and notes the launcher
//! it came from. A tile the handover writes for the first time is written
//! whole in its insert, never inserted then edited in the same step, so its
//! Undo takes it out exactly as it went in.

// -- Crate Imports --
use super::super::StartRecords;
use super::super::record_id::{IdDrawer, IdSource};
use super::super::target::TileTarget;
use super::diff::{diff, set};
use super::tree::{Node, NodeId, TileNode, build_tree};
use crate::config::config_file::LauncherEntry;
use crate::config::settings::StoreOperation;

/// The operations turning every launcher tile into an ordinary one, and the
/// sections of those tiles.
pub fn launcher_tile_operations(
    records: &StartRecords,
    launchers: &[LauncherEntry],
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> (Vec<StoreOperation>, Vec<String>) {
    if launchers.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let tree = build_tree(records, launchers);
    let mut ids = IdDrawer::new(source, &records.span_names, held_ids);
    let (mut operations, drawn) = diff(&tree, &tree, &mut ids);
    let section_of = |id: &NodeId| match id {
        NodeId::Record(section) => Some(section.clone()),
        NodeId::Fresh(_) => drawn
            .iter()
            .find(|(fresh, _)| fresh == id)
            .map(|(_, section)| section.clone()),
    };
    let mut tiles = Vec::new();
    for tile in tiles_of(&tree) {
        let Some(TileTarget::Launcher(name)) = &tile.target else {
            continue;
        };
        let Some(launcher) = launchers
            .iter()
            .find(|launcher| launcher.section_name.eq_ignore_ascii_case(name))
        else {
            continue;
        };
        let Some(section) = section_of(&tile.id) else {
            continue;
        };
        let mut keys = vec![("target", format!("path:{}", launcher.target))];
        if tile.name.is_none() && !launcher.label.is_empty() {
            keys.push(("label", launcher.label.clone()));
        }
        keys.push(("migrated_from", launcher.section_name.to_ascii_lowercase()));
        let inserted = operations.iter_mut().find_map(|operation| match operation {
            StoreOperation::InsertRecord {
                section: written,
                lines,
                ..
            } if *written == section => Some(lines),
            _ => None,
        });
        match inserted {
            Some(lines) => {
                for (key, value) in keys {
                    set_line(lines, key, value);
                }
            }
            None => {
                for (key, value) in keys {
                    operations.push(set(&section, key, value));
                }
            }
        }
        tiles.push(section);
    }
    (operations, tiles)
}

/// `lines` with `key` written as `value`: its line replaced, or added.
fn set_line(lines: &mut Vec<String>, key: &str, value: String) {
    let line = format!("{key} = {value}");
    let held = lines.iter_mut().find(|held| {
        held.split_once('=')
            .is_some_and(|(written, _)| written.trim().eq_ignore_ascii_case(key))
    });
    match held {
        Some(held) => *held = line,
        None => lines.push(line),
    }
}

/// What writing Start exactly as it shows takes: every page and tile with
/// no record yet, the first tiles included.
pub fn materialize_layout(records: &StartRecords, ids: &mut IdDrawer<'_>) -> Vec<StoreOperation> {
    let tree = build_tree(records, &[]);
    diff(&tree, &tree, ids).0
}

/// Every tile of the tree, those in folders included.
fn tiles_of(tree: &super::tree::Tree) -> Vec<&TileNode> {
    let mut tiles = Vec::new();
    for page in &tree.pages {
        for child in &page.children {
            match child {
                Node::Tile(tile) => tiles.push(tile),
                Node::Folder(folder) => tiles.extend(folder.children.iter()),
            }
        }
    }
    tiles
}
