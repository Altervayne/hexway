//! Where the side panel's items Start shows are written. Start leaves off an
//! action whose entry it cannot show and an item it cannot read, so the n-th
//! item it shows is the n-th of those written that it shows, and the n-th
//! icon of a row likewise among the row's entries.

// -- Crate Imports --
use crate::config::look::{BandEntry, SideItem};

/// Whether Start shows `item`: an action whose entry it shows, every icon
/// row and divider, never an item it cannot read.
fn item_shows(item: &SideItem, shows: &dyn Fn(&BandEntry) -> bool) -> bool {
    match item {
        SideItem::Action(entry) => shows(entry),
        SideItem::Icons(_) | SideItem::Divider => true,
        SideItem::Unreadable(_) => false,
    }
}

/// Where the shown item `place` is written.
pub(super) fn stored_item(items: &[SideItem], shows: &dyn Fn(&BandEntry) -> bool, place: usize) -> Option<usize> {
    (0..items.len()).filter(|at| item_shows(&items[*at], shows)).nth(place)
}

/// Where an item put before the shown item `place` is written: just before
/// it, or at the end past every shown one.
pub(super) fn insert_point(items: &[SideItem], shows: &dyn Fn(&BandEntry) -> bool, place: usize) -> usize {
    stored_item(items, shows, place).unwrap_or(items.len())
}

/// Where the shown icon `place` of a row is written.
pub(super) fn stored_entry(entries: &[BandEntry], shows: &dyn Fn(&BandEntry) -> bool, place: usize) -> Option<usize> {
    (0..entries.len()).filter(|at| shows(&entries[*at])).nth(place)
}

/// Where an icon put before the shown icon `place` of a row is written.
pub(super) fn entry_point(entries: &[BandEntry], shows: &dyn Fn(&BandEntry) -> bool, place: usize) -> usize {
    stored_entry(entries, shows, place).unwrap_or(entries.len())
}

/// The entry of the shown item `index`, or of its shown icon `entry` in an
/// icon row; `None` for a divider, an empty row, or a place past them.
pub fn shown_entry(
    items: &[SideItem],
    shows: &dyn Fn(&BandEntry) -> bool,
    index: usize,
    entry: Option<usize>,
) -> Option<BandEntry> {
    match (items.get(stored_item(items, shows, index)?)?, entry) {
        (SideItem::Action(held), None) => Some(held.clone()),
        (SideItem::Icons(entries), Some(entry)) => entries.get(stored_entry(entries, shows, entry)?).cloned(),
        _ => None,
    }
}
