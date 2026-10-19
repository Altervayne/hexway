//! The fields of a kept record an edit changed: its place (`parent`,
//! `order`, `col` and `row`, `size`), its name, a tile's look and a label's
//! alignment. Each is set
//! only where the record differs, so an untouched record is never rewritten.
//! A tile gone into a folder keeps the cell it had on its page, which a
//! folder's tiles never use, so undoing the step finds the record as it was.

// -- Crate Imports --
use super::diff::{Place, set};
use super::tree::{Node, Stored, TileNode};
use crate::config::settings::StoreOperation;
use crate::config::start::appearance::APPEARANCE_KEYS;
use crate::config::start::footprint::Footprint;
use crate::config::start::label::LabelAlign;

/// Set `parent`, `order`, the cell and `size` where the record differs from
/// the place; `size` is written as `size_text` says. A footprint clamped as
/// it was read equals the node's, so it is never written back on its own.
pub(super) fn placement_changes(
    section: &str,
    stored: &Stored,
    place: Place<'_>,
    (size, size_text): (Footprint, String),
    operations: &mut Vec<StoreOperation>,
) {
    if !stored.parent.eq_ignore_ascii_case(place.parent) {
        operations.push(set(section, "parent", place.parent.to_owned()));
    }
    let moved = place.touched || !stored.parent.eq_ignore_ascii_case(place.parent);
    if let Some(order) = place.order.filter(|order| moved && stored.order != Some(*order)) {
        operations.push(set(section, "order", order.to_string()));
    }
    if let Some(cell) = place.cell.filter(|cell| moved && stored.cell != Some((cell.column, cell.row))) {
        operations.push(set(section, "col", cell.column.to_string()));
        operations.push(set(section, "row", cell.row.to_string()));
    }
    if stored.size != size {
        operations.push(set(section, "size", size_text));
    }
}

/// Set a label's `align` when it changed.
pub(super) fn align_change(section: &str, stored: &Stored, align: LabelAlign, operations: &mut Vec<StoreOperation>) {
    if stored.align != align {
        operations.push(set(section, "align", align.token().to_owned()));
    }
}

/// Set or remove a name key that changed.
pub(super) fn name_change(
    section: &str,
    key: &str,
    stored: &Stored,
    name: Option<&String>,
    operations: &mut Vec<StoreOperation>,
) {
    if stored.name.as_ref() == name {
        return;
    }
    operations.push(match name {
        Some(name) => set(section, key, name.clone()),
        None => StoreOperation::RemoveKey {
            section: section.to_owned(),
            key: key.to_owned(),
        },
    });
}

/// Set the look keys a tile's new look writes and remove those it no longer
/// does, when its look changed.
pub(super) fn appearance_changes(
    section: &str,
    stored: &Stored,
    tile: &TileNode,
    operations: &mut Vec<StoreOperation>,
) {
    if stored.appearance == tile.appearance {
        return;
    }
    let entries = tile.appearance.entries();
    for key in APPEARANCE_KEYS {
        match entries.iter().find(|(written, _)| *written == key) {
            Some((_, value)) => operations.push(set(section, key, value.clone())),
            None => operations.push(StoreOperation::RemoveKey {
                section: section.to_owned(),
                key: key.to_owned(),
            }),
        }
    }
}

/// The order each child of a page is written with: 1..n on a page the edit
/// touched; on any other, a child keeps its own, and one written for the
/// first time takes the next after those before it, so it sorts where it
/// shows, or none after a child that has none.
pub(super) fn child_orders(children: &[Node], touched: bool) -> Vec<Option<u32>> {
    if touched {
        return (1..=children.len() as u32).map(Some).collect();
    }
    let mut last = Some(0u32);
    children
        .iter()
        .map(|child| match child.stored() {
            Some(stored) => {
                last = match (last, stored.order) {
                    (Some(held), Some(order)) => Some(held.max(order)),
                    _ => None,
                };
                stored.order
            }
            None => {
                last = last.map(|held| held + 1);
                last
            }
        })
        .collect()
}
