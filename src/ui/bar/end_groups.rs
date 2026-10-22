//! The End zone's groups as the placement packs them: telemetry, the tray's
//! cells with Hexway's indicators, and the system modules, and the gaps
//! between neighbouring cells of the tray group.

// -- Crate Imports --
use super::plan::Item;
use super::spec::ModuleKind;

/// Whether `item` is a cell of the tray group: the chevron, a tray icon, or
/// one of Hexway's indicators.
pub(super) fn is_cell(item: &Item) -> bool {
    matches!(item.module.kind, ModuleKind::Indicator(_) | ModuleKind::TrayChevron | ModuleKind::TrayIcon(_))
}

/// The gaps between neighbouring cells of `group`, `gap` each.
pub(super) fn inner_gaps(group: &[Item], gap: f32) -> f32 {
    group.windows(2).filter(|pair| is_cell(&pair[0]) && is_cell(&pair[1])).count() as f32 * gap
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
