//! Hexspan's page: its shortcut, the unit shown first and the edge snapping.

// -- Crate Imports --
use crate::config::{HexpickKey, RulerUnit, StoreOperation};
use crate::ui::settings::copy;
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::rows::{Control, ON_OFF, RowId, RowSpec, row};

pub(in crate::ui::settings) const HEXSPAN: &[RowSpec] = &[
    row(RowId::MeasureHotkey, copy::MEASURE_HOTKEY, None, Control::Hotkey),
    row(RowId::RulerUnit, copy::RULER_UNIT, None, Control::Segmented(copy::RULER_UNIT_CHOICES)),
    row(RowId::SnapToEdges, copy::SNAP_TO_EDGES, None, ON_OFF),
];

/// The units, in the row's order.
const UNITS: [RulerUnit; 2] = [RulerUnit::Px, RulerUnit::Dip];

/// The place of the unit chosen.
pub(super) fn chosen_unit(model: &SettingsModel) -> Option<usize> {
    let chosen = model.screen_tools.settings.ruler.unit;
    UNITS.iter().position(|unit| *unit == chosen)
}

/// The change choosing unit `index` makes.
pub(super) fn unit_operation(index: usize) -> Option<StoreOperation> {
    Some(HexpickKey::RulerUnit.operation(UNITS.get(index)?.token()))
}
