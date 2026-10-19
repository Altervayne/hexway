//! A setup file's folders, labels and tiles, under the pages its import
//! wrote, and its bar pins. A child whose page or folder the file does not
//! hold stays out, as does one parented to anything but a page (or, for a
//! tile, a folder), or aiming at what a tile or pin cannot open; a folder's
//! or a label's size is written as its class reads it, held inside its
//! bounds, and a label's text through the label's normalization; a tile that runs a
//! command or routine runs the one its import mapped to, or stays out; a pin
//! opens an app or a path only; an app or path the person already has on
//! Start, or on the bar, is not pinned again. A tile or pin that opens a path
//! or a link is marked as imported, which its first ask says. A cell a child
//! does not fit the grid at stays out of the import.

// -- Std Imports --
use std::collections::HashSet;

// -- Crate Imports --
use super::import::{ImportPlan, LeftOut};
use super::import_records::{Map, insert, lines_of, marked};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::settings::SettingsStore;
use crate::config::start::{
    Footprint, FootprintBounds, GROUP_FOOTPRINTS, IdDrawer, LABEL_FOOTPRINTS, TileSize, TileTarget,
    normalize_label_text,
};
use crate::config::{cell_at, on_grid};

/// Whether the section `value` names is of one of `classes`.
fn is_of(value: &str, classes: &[&str]) -> bool {
    let lower = value.trim().to_ascii_lowercase();
    classes.iter().any(|class| lower.starts_with(class))
}

/// Whether `target`, in lower case, opens a path or a link: what asks
/// before its first run.
fn opens_path_or_link(target: &str) -> bool {
    target.starts_with("path:") || target.starts_with("url:")
}

/// Plan the file's folders, then its tiles, into `plan`. `pinned` holds the
/// targets the person's Start already shows, in lower case.
pub(super) fn plan_children(
    document: &IniDocument,
    ids: &mut IdDrawer<'_>,
    map: &mut Map,
    pinned: &HashSet<String>,
    plan: &mut ImportPlan,
) {
    let of_class = |class: &str| -> Vec<&IniSection> {
        document
            .sections()
            .iter()
            .filter(|section| section.name.to_ascii_lowercase().starts_with(class))
            .collect()
    };
    for folder in of_class("folder.") {
        let fresh = format!("folder.{}", ids.draw());
        let size = read_size(folder, GROUP_FOOTPRINTS);
        let fits = cell_fits(folder, size.unwrap_or(GROUP_FOOTPRINTS.default));
        let parent = |key: &str, value: &str| -> Option<Option<String>> {
            match key {
                "parent" if is_of(value, &["page."]) => Some(Some(map.get(value)?)),
                "parent" => None,
                "col" | "row" if !fits => Some(None),
                "size" => Some(size.map(|size| GROUP_FOOTPRINTS.written(size))),
                _ => Some(Some(value.to_owned())),
            }
        };
        match lines_of(folder, &fresh, map, plan, &parent) {
            Some(lines) => {
                map.put(&folder.name, fresh.clone());
                plan.operations.push(insert(&fresh, lines));
            }
            None => plan.leave_out(LeftOut::Unresolved, 1),
        }
    }
    for label in of_class("label.") {
        let fresh = format!("label.{}", ids.draw());
        let size = read_size(label, LABEL_FOOTPRINTS);
        let fits = cell_fits(label, size.unwrap_or(LABEL_FOOTPRINTS.default));
        let rewrite = |key: &str, value: &str| -> Option<Option<String>> {
            match key {
                "parent" if is_of(value, &["page."]) => Some(Some(map.get(value)?)),
                "parent" => None,
                "col" | "row" if !fits => Some(None),
                "size" => Some(size.map(|size| LABEL_FOOTPRINTS.written(size))),
                "text" => Some(Some(normalize_label_text(value)).filter(|text| !text.is_empty())),
                _ => Some(Some(value.to_owned())),
            }
        };
        match lines_of(label, &fresh, map, plan, &rewrite) {
            Some(lines) => plan.operations.push(insert(&fresh, lines)),
            None => plan.leave_out(LeftOut::Unresolved, 1),
        }
    }
    for tile in of_class("tile.") {
        let target = tile
            .entry("target")
            .map(|entry| entry.value.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let shown_already =
            (target.starts_with("app:") || target.starts_with("path:")) && pinned.contains(&target);
        if shown_already {
            plan.leave_out(LeftOut::AlreadyThere, 1);
            continue;
        }
        let fresh = format!("tile.{}", ids.draw());
        let size = tile
            .entry("size")
            .and_then(|entry| TileSize::parse(entry.value.trim()).ok())
            .unwrap_or(TileSize::Medium);
        let fits = cell_fits(tile, size.footprint());
        let rewrite = |key: &str, value: &str| -> Option<Option<String>> {
            let lower = value.to_ascii_lowercase();
            match key {
                "parent" if is_of(value, &["page.", "folder."]) => Some(Some(map.get(value)?)),
                "parent" => None,
                "col" | "row" if !fits => Some(None),
                "target" => match TileTarget::parse(value).ok()? {
                    TileTarget::Routine(_) | TileTarget::Command(_) => Some(Some(map.get(&lower)?)),
                    TileTarget::Launcher(_) => None,
                    _ => Some(Some(value.to_owned())),
                },
                _ => Some(Some(value.to_owned())),
            }
        };
        match lines_of(tile, &fresh, map, plan, &rewrite) {
            Some(lines) => {
                let lines = if opens_path_or_link(&target) {
                    marked(lines)
                } else {
                    lines
                };
                plan.operations.push(insert(&fresh, lines));
                plan.tiles += 1;
            }
            None => plan.leave_out(LeftOut::Unresolved, 1),
        }
    }
}

/// The file's bar pins after the person's, an app or path already pinned
/// left out.
pub(super) fn plan_pins(
    store: &SettingsStore,
    document: &IniDocument,
    ids: &mut IdDrawer<'_>,
    map: &Map,
    plan: &mut ImportPlan,
) {
    let held: HashSet<String> = store
        .pins()
        .iter()
        .map(|pin| pin.target.to_text().to_ascii_lowercase())
        .collect();
    let mut order = store.pins().len();
    for pin in document
        .sections()
        .iter()
        .filter(|section| section.name.to_ascii_lowercase().starts_with("pin."))
    {
        let target = pin
            .entry("target")
            .map(|entry| entry.value.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let pinnable = matches!(
            TileTarget::parse(&target),
            Ok(TileTarget::App(_) | TileTarget::Path(_))
        );
        if !pinnable {
            plan.leave_out(LeftOut::Unresolved, 1);
            continue;
        }
        if held.contains(&target) {
            plan.leave_out(LeftOut::AlreadyThere, 1);
            continue;
        }
        order += 1;
        let fresh = format!("pin.{}", ids.draw());
        let position = order.to_string();
        let rewrite = |key: &str, value: &str| -> Option<Option<String>> {
            Some(Some(if key == "order" {
                position.clone()
            } else {
                value.to_owned()
            }))
        };
        if let Some(lines) = lines_of(pin, &fresh, map, plan, &rewrite) {
            let lines = if opens_path_or_link(&target) {
                marked(lines)
            } else {
                lines
            };
            plan.operations.push(insert(&fresh, lines));
            plan.pins += 1;
        }
    }
}

/// A group's or a label's `size` as its class reads it, held inside its
/// bounds: what the import writes in its place. `None` when it cannot be
/// read, which leaves the class's default.
fn read_size(section: &IniSection, bounds: FootprintBounds) -> Option<Footprint> {
    section.entry("size").and_then(|entry| bounds.read(&entry.value))
}

/// Whether `section` names a cell its item fits on the grid at: both `col`
/// and `row`, whole numbers, at `footprint`. A cell that does not is left
/// out of the import, so the item takes the first free place.
fn cell_fits(section: &IniSection, footprint: Footprint) -> bool {
    let number = |key: &str| {
        section
            .entry(key)
            .and_then(|entry| entry.value.trim().parse::<u32>().ok())
    };
    match (number("col"), number("row")) {
        (Some(column), Some(row)) => on_grid(cell_at((column, row), footprint.cells())),
        _ => false,
    }
}
