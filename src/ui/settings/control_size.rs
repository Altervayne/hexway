//! How much room a row's control takes, measured with the fonts it draws in:
//! the layout reads this to put the control beside the row's text, or under
//! it. A list, the band and an open inline confirm always go under.

// -- Crate Imports --
use super::copy;
use super::model::SettingsModel;
use super::rows::{Control, RowId, RowSpec};
use super::values::custom_thickness;
use crate::render::TextStyle;
use crate::ui::controls::{
    BUTTON_HEIGHT, CHECKBOX_SIDE, FIELD_HEIGHT, SWITCH_HEIGHT, SWITCH_WIDTH, WELL_HEIGHT, flow,
    segmented_size, swatches_size, well_width, widest_line,
};

/// A band list's row, the menu's, and a list line.
pub(in crate::ui) const BAND_ROW: f32 = 40.0;
pub(in crate::ui) const MENU_ROW: f32 = 32.0;
pub(in crate::ui) const LINE_ROW: f32 = 36.0;
/// The field a thickness of its own is typed in.
pub(in crate::ui) const THICKNESS_FIELD_WIDTH: f32 = 64.0;
pub(in crate::ui) const HEX_FIELD_WIDTH: f32 = 112.0;

/// The thickness unit after its field, with the gap before it.
pub(in crate::ui) fn unit_width(measure: &dyn Fn(&str, TextStyle) -> f32) -> f32 {
    (6.0 + measure(copy::UNIT_DIP, TextStyle::Caption)).ceil()
}

/// The hotkey well's width: its prompt, its empty line, the widest chord
/// that can be recorded, and the most modifiers held while recording.
pub(in crate::ui) fn hotkey_well_width(measure: &dyn Fn(&str, TextStyle) -> f32) -> f32 {
    let widest_chord = [
        copy::KEY_CTRL,
        copy::KEY_ALT,
        copy::KEY_SHIFT,
        copy::KEY_SPACE,
    ];
    let all_held = [
        copy::KEY_CTRL,
        copy::KEY_ALT,
        copy::KEY_SHIFT,
        copy::KEY_WIN,
    ];
    well_width(
        measure,
        &[copy::RECORDING_PROMPT, copy::NO_SHORTCUT],
        &[&widest_chord, &all_held],
    )
}

/// Between a hotkey row's well and buttons, and between their lines when
/// they wrap.
pub(in crate::ui) const HOTKEY_GAP: f32 = 8.0;

/// The widths of a hotkey row's parts in order: the well, Change, Clear,
/// and Try it for Start's.
pub(in crate::ui) fn hotkey_parts(id: RowId, measure: &dyn Fn(&str, TextStyle) -> f32) -> Vec<f32> {
    let button = |label: &str| (measure(label, TextStyle::Caption) + 16.0).ceil();
    let mut parts = vec![
        hotkey_well_width(measure),
        button(copy::CHANGE),
        button(copy::CLEAR),
    ];
    if id == RowId::StartHotkey {
        parts.push(button(copy::TRY_IT));
    }
    parts
}

/// The room a control takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct ControlSize {
    pub(in crate::ui) width: f32,
    pub(in crate::ui) height: f32,
    /// It goes under the row's text whatever room there is beside it.
    pub(in crate::ui) forced_wide: bool,
}

const fn size(width: f32, height: f32) -> ControlSize {
    ControlSize {
        width,
        height,
        forced_wide: false,
    }
}

/// The room `spec`'s control takes, wrapped to fit `room` where it can.
pub(in crate::ui) fn control_size(
    model: &SettingsModel,
    spec: RowSpec,
    confirming: bool,
    band_menu: bool,
    room: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
) -> ControlSize {
    let button = |label: &str, small: bool| {
        let padding = if small { 8.0 } else { 12.0 };
        (measure(label, TextStyle::Caption) + padding * 2.0).ceil()
    };
    let wide = |height: f32| ControlSize {
        width: room,
        height,
        forced_wide: true,
    };
    match spec.control {
        Control::Segmented(labels) => {
            let widths: Vec<f32> = labels
                .iter()
                .map(|label| measure(label, TextStyle::Body))
                .collect();
            let field = if spec.id == RowId::Thickness && custom_thickness(model).is_some() {
                8.0 + THICKNESS_FIELD_WIDTH + unit_width(measure)
            } else {
                0.0
            };
            let (width, height) = segmented_size(&widths, room - field);
            size(width + field, height)
        }
        Control::Switch => size(SWITCH_WIDTH, SWITCH_HEIGHT),
        Control::Checkbox => size(CHECKBOX_SIDE, CHECKBOX_SIDE),
        Control::Swatches => {
            let (width, height) = swatches_size(7, room);
            size(width, height)
        }
        Control::HexField => size(HEX_FIELD_WIDTH, FIELD_HEIGHT),
        Control::Hotkey => {
            let parts = hotkey_parts(spec.id, measure);
            let lines = flow(&parts, HOTKEY_GAP, room);
            let count = lines.len().max(1) as f32;
            let height = count * WELL_HEIGHT + (count - 1.0) * HOTKEY_GAP;
            size(widest_line(&parts, HOTKEY_GAP, &lines), height)
        }
        Control::BandList => {
            let menu = if band_menu {
                model.band_choices.len().max(1) as f32 * MENU_ROW + 8.0
            } else {
                0.0
            };
            wide(model.band.len() as f32 * BAND_ROW + 8.0 + BUTTON_HEIGHT + menu)
        }
        Control::Button(label) => size(button(label, false), BUTTON_HEIGHT),
        Control::Lines => wide(line_count(model, spec.id).max(1) as f32 * LINE_ROW),
        Control::Confirm(_) if confirming => wide(20.0 + 8.0 + BUTTON_HEIGHT),
        Control::Confirm(label) => size(button(label, false), BUTTON_HEIGHT),
    }
}

/// How many lines a list row shows.
pub(in crate::ui) fn line_count(model: &SettingsModel, id: RowId) -> usize {
    match id {
        RowId::Locks => model.settings.locks().len(),
        RowId::Folders => model.folders.len(),
        _ => 0,
    }
}
