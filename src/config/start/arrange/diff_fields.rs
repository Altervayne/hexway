//! The fields of a kept record an edit changed: its place (`parent`,
//! `order`, `size`), its name, and a tile's look. Each is set only where the
//! record differs, so an untouched record is never rewritten.

// -- Crate Imports --
use super::diff::{Place, set};
use super::tree::{Stored, TileNode};
use crate::config::settings::StoreOperation;
use crate::config::start::appearance::APPEARANCE_KEYS;
use crate::config::start::size::TileSize;

/// Set `parent`, `order` and `size` where the record differs from the place.
pub(super) fn placement_changes(
    section: &str,
    stored: &Stored,
    place: Place<'_>,
    size: TileSize,
    operations: &mut Vec<StoreOperation>,
) {
    if !stored.parent.eq_ignore_ascii_case(place.parent) {
        operations.push(set(section, "parent", place.parent.to_owned()));
    }
    if (place.touched || !stored.parent.eq_ignore_ascii_case(place.parent))
        && stored.order != Some(place.order)
    {
        operations.push(set(section, "order", place.order.to_string()));
    }
    if stored.size != size {
        operations.push(set(section, "size", size.token().to_owned()));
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
