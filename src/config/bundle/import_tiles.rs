//! A setup file's tab panels (`import_panels`), folders, labels and tiles,
//! under the pages its import wrote, and its bar pins. A child whose page,
//! tab or folder the file does not hold stays out, as does one parented to
//! anything but a page or a tab (or, for a tile, a folder), or aiming at what
//! a tile or pin cannot open; a folder's or a label's size is written as its
//! class reads it, held inside its bounds, and a label's text through the
//! label's normalization; a tile that runs a command or routine runs the one
//! its import mapped to, or stays out; a pin opens an app or a path only; an
//! app or path the person already has on Start, or on the bar, is not pinned
//! again. A tile or pin that opens a path or a link is marked as imported,
//! which its first ask says. A cell a child does not fit its page's or its
//! tab's grid at stays out of the import.

// -- Crate Imports --
use super::held::Held;
use super::import::{Healed, ImportPlan, LeftOut};
use super::import_panels::{cell_fits, grid_of, is_of, of_class, plan_panels};
use super::import_records::{Map, insert, lines_of, marked};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::settings::SettingsStore;
use crate::config::start::{
    Footprint, FootprintBounds, GROUP_FOOTPRINTS, IdDrawer, LABEL_FOOTPRINTS, TileSize, TileTarget,
    normalize_label_text,
};

/// Whether `target`, in lower case, opens a path or a link: what asks
/// before its first run.
fn opens_path_or_link(target: &str) -> bool {
    target.starts_with("path:") || target.starts_with("url:")
}

/// Whether `held` has the app or the program `section`, written with `target`,
/// opens.
fn is_held(section: &IniSection, target: &TileTarget, held: &Held<'_>) -> bool {
    held.has(target, section.entry("target_path").map(|entry| entry.value.trim()))
}

/// Plan the file's folders, then its tiles, into `plan`. `pinned` holds
/// what the person's Start already shows.
pub(super) fn plan_children(
    document: &IniDocument,
    ids: &mut IdDrawer<'_>,
    map: &mut Map,
    pinned: &Held<'_>,
    plan: &mut ImportPlan,
) {
    let grids = plan_panels(document, ids, map, plan);
    let of_class = |class: &str| -> Vec<&IniSection> { of_class(document, class) };
    for folder in of_class("folder.") {
        let fresh = format!("folder.{}", ids.draw());
        let size = read_size(folder, GROUP_FOOTPRINTS);
        let fits = cell_fits(folder, size.unwrap_or(GROUP_FOOTPRINTS.default), grid_of(folder, &grids));
        let parent = |key: &str, value: &str| -> Option<Option<String>> {
            match key {
                "parent" if is_of(value, &["page.", "tab."]) => Some(Some(map.get(value)?)),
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
        let fits = cell_fits(label, size.unwrap_or(LABEL_FOOTPRINTS.default), grid_of(label, &grids));
        let rewrite = |key: &str, value: &str| -> Option<Option<String>> {
            match key {
                "parent" if is_of(value, &["page.", "tab."]) => Some(Some(map.get(value)?)),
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
        let shown_already = matches!(TileTarget::parse(&target), Ok(opened @ (TileTarget::App(_) | TileTarget::Path(_)))
            if is_held(tile, &opened, pinned));
        if shown_already {
            plan.leave_out(LeftOut::AlreadyThere, 1);
            continue;
        }
        let fresh = format!("tile.{}", ids.draw());
        let size = tile
            .entry("size")
            .and_then(|entry| TileSize::parse(entry.value.trim()).ok())
            .unwrap_or(TileSize::Medium);
        let fits = cell_fits(tile, size.footprint(), grid_of(tile, &grids));
        let rewrite = |key: &str, value: &str| -> Option<Option<String>> {
            let lower = value.to_ascii_lowercase();
            match key {
                "parent" if is_of(value, &["page.", "tab.", "folder."]) => Some(Some(map.get(value)?)),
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
    (store, healed): (&SettingsStore, Option<Healed<'_>>),
    document: &IniDocument,
    ids: &mut IdDrawer<'_>,
    map: &Map,
    plan: &mut ImportPlan,
) {
    let mut held = Held::new(healed, document);
    for pin in store.pins() {
        held.add(&pin.target, pin.target_path.as_deref());
    }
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
        let Ok(opened @ (TileTarget::App(_) | TileTarget::Path(_))) = TileTarget::parse(&target) else {
            plan.leave_out(LeftOut::Unresolved, 1);
            continue;
        };
        if is_held(pin, &opened, &held) {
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
