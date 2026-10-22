//! Whether a handover leaves the setup as it was: the settings as they
//! resolve, `config.ini`'s own locks and launchers aside, and Start's pages,
//! each label as it reads, each tab panel with every tab's items, and each
//! tile at its size and its cell opening the same thing, a launcher's
//! tile counting as the path it opens. Names are not compared: a tile written for the first
//! time shows its app's name, as after any first edit of Start. A launcher a
//! handover already copied is left out of the comparison: its locked tile
//! goes, and its copy already stands on both sides.

// -- Crate Imports --
use crate::config::config_file::LauncherEntry;
use crate::config::resolve::EffectiveSettings;
use crate::config::start::{CellPlacement, StartItem, StartLayout, StartTile, TileTarget};

/// Whether `after` resolves to what `before` did, launchers and locks aside.
pub fn same_settings(before: &EffectiveSettings, after: &EffectiveSettings) -> bool {
    before.same_as(after)
}

/// Whether `after` holds the pages `before` showed with `launchers`, the
/// launchers still to hand over; a launcher's tile not among them counts as
/// nothing on either side.
pub fn same_start(before: &StartLayout, launchers: &[LauncherEntry], after: &StartLayout) -> bool {
    // Each page's items as text, cell first, sorted: the order records sort
    // in may change, where each item shows must not.
    let shape = |layout: &StartLayout, launchers: &[LauncherEntry]| -> Vec<Vec<String>> {
        layout
            .pages
            .iter()
            .map(|page| {
                grid_shape(&page.items, &page.cells, launchers)
            })
            .collect()
    };
    shape(before, launchers) == shape(after, &[])
}

/// A page's or a tab's items as text, cell first, sorted.
fn grid_shape(items: &[StartItem], cells: &[CellPlacement], launchers: &[LauncherEntry]) -> Vec<String> {
    let mut shapes: Vec<String> = items
        .iter()
        .zip(cells)
        .filter_map(|(item, cell)| {
            let at = format!("{},{}", cell.column, cell.row);
            match item {
                StartItem::Tile(tile) => tile_shape(tile, launchers).map(|shape| format!("{at} {shape}")),
                StartItem::Folder { size, tiles, .. } => {
                    let inner: Vec<String> = tiles
                        .iter()
                        .filter_map(|tile| tile_shape(tile, launchers))
                        .collect();
                    Some(format!("{at} folder {} [{}]", size.text(), inner.join("; ")))
                }
                StartItem::Label(label) => Some(format!(
                    "{at} label {} {} {}",
                    label.size.text(),
                    label.align.token(),
                    label.text
                )),
                StartItem::Panel(panel) => {
                    let tabs: Vec<String> = panel
                        .tabs
                        .iter()
                        .map(|tab| format!("{}: {}", tab.name, grid_shape(&tab.items, &tab.cells, launchers).join("; ")))
                        .collect();
                    Some(format!("{at} panel {} [{}]", panel.size.text(), tabs.join(" | ")))
                }
            }
        })
        .collect();
    shapes.sort();
    shapes
}

/// A tile as the comparison sees it: its size and what it opens; `None` for
/// a launcher's tile not in `launchers`.
fn tile_shape(tile: &StartTile, launchers: &[LauncherEntry]) -> Option<String> {
    let opens = match &tile.target {
        Some(TileTarget::Launcher(name)) => launchers
            .iter()
            .find(|launcher| launcher.section_name.eq_ignore_ascii_case(name))
            .map(|launcher| format!("path:{}", launcher.target))?,
        Some(target) => target.to_text(),
        None => String::new(),
    };
    Some(format!("{} {opens}", tile.size.token()))
}
