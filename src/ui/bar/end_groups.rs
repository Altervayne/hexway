//! The End zone's groups as the placement packs them: telemetry, the tray's
//! cells with Hexway's indicators, and the system modules, and the gaps
//! between neighbouring cells of the tray group, or the rows of a Wide bar's
//! grid in their place.

// -- Crate Imports --
use super::metrics::indicator_gap;
use super::plan::Item;
use super::spec::{BarSpec, ModuleKind};
use super::tray_grid::{grid_main, is_grid_group};

/// Whether a module of `kind` is a cell of the tray group: the chevron, a
/// tray icon, or one of Hexway's indicators.
pub(super) fn is_cell_kind(kind: ModuleKind) -> bool {
    matches!(kind, ModuleKind::Indicator(_) | ModuleKind::TrayChevron | ModuleKind::TrayIcon(_))
}

/// Whether `item` is a cell of the tray group.
pub(super) fn is_cell(item: &Item) -> bool {
    is_cell_kind(item.module.kind)
}

/// The gaps between neighbouring cells of `group`, `gap` each.
pub(super) fn inner_gaps(group: &[Item], gap: f32) -> f32 {
    group.windows(2).filter(|pair| is_cell(&pair[0]) && is_cell(&pair[1])).count() as f32 * gap
}

/// A group's extent along the bar: a grid's rows, else its footprints and
/// the gaps between its cells.
pub(super) fn group_main(spec: &BarSpec, group: &[Item], footprint_of: &dyn Fn(&Item) -> f32) -> f32 {
    if is_grid_group(spec, group) {
        return grid_main(group.len());
    }
    group.iter().map(footprint_of).sum::<f32>() + inner_gaps(group, indicator_gap(spec))
}

/// The End zone's groups, in the zone's order: telemetry makes a group,
/// the tray's cells and Hexway's indicators the tray's, the system modules (quick settings, the
/// clock, the Notifications element) another, and neighbours of one group
/// share it.
pub(super) fn end_groups(items: Vec<Item>) -> Vec<Vec<Item>> {
    let group_of = |kind: ModuleKind| match kind {
        ModuleKind::Telemetry => 0,
        ModuleKind::Indicator(_) | ModuleKind::TrayChevron | ModuleKind::TrayIcon(_) => 1,
        _ => 2,
    };
    let mut groups: Vec<Vec<Item>> = Vec::new();
    for item in items {
        match groups.last_mut() {
            Some(group) if group_of(group[0].module.kind) == group_of(item.module.kind) => {
                group.push(item);
            }
            _ => groups.push(vec![item]),
        }
    }
    groups
}
