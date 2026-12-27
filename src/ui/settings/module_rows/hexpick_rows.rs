//! Hexpick's page: its shortcut and the format a pick copies.

// -- Crate Imports --
use crate::config::{CopyFormat, HexpickKey, StoreOperation};
use crate::ui::settings::copy;
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::rows::{Control, RowId, RowSpec, row};

pub(in crate::ui::settings) const HEXPICK: &[RowSpec] = &[
    row(RowId::PickHotkey, copy::PICK_HOTKEY, None, Control::Hotkey),
    row(RowId::CopyFormat, copy::COPY_FORMAT, None, Control::Segmented(copy::COPY_FORMAT_CHOICES)),
];

/// The copy formats, in the row's order.
const FORMATS: [CopyFormat; 3] = [CopyFormat::Hex, CopyFormat::Rgb, CopyFormat::Hsl];

/// The place of the copy format chosen.
pub(super) fn chosen_format(model: &SettingsModel) -> Option<usize> {
    let chosen = model.screen_tools.settings.picker.copy_format;
    FORMATS.iter().position(|format| *format == chosen)
}

/// The change choosing format `index` makes to Hexpick's file.
pub(super) fn format_operation(index: usize) -> Option<StoreOperation> {
    Some(HexpickKey::CopyFormat.operation(FORMATS.get(index)?.token()))
}
