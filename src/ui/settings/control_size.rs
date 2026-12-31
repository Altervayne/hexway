//! How much room a row's control takes, measured with the fonts it draws in:
//! the layout reads this to put the control beside the row's text, or under
//! it. A list, the side panel's list and an open inline confirm always go under.

// -- Crate Imports --
use super::radio_lines::{option_height, option_lines};
use super::clipboard_meter::{clipboard_size, value_style};
use super::copy;
use super::model::SettingsModel;
use super::edge_cross::{CROSS_HEIGHT, cross_width};
use super::row_extras::ACCENTS;
use super::row_value::{VALUE_HEIGHT, row_value};
use super::rows::{Control, RowId, RowSpec};
use super::screen_map_draw::{MAP_GAP, MAP_HEIGHT};
use super::screen_text::option_names;
use super::screen_values::edge_name;
use crate::config::DockEdge;
use super::values::custom_thickness;
use crate::locale::Catalog;
use crate::render::TextStyle;
use crate::ui::controls::{
    BUTTON_HEIGHT, CHECKBOX_SIDE, FIELD_HEIGHT, SWATCH_GAP, SWITCH_HEIGHT, SWITCH_WIDTH,
    WELL_HEIGHT, flow, segmented_size, swatch_cell_width, swatches_size, well_width, widest_line,
};

/// A side panel list's line, a menu row, and a list line.
pub(in crate::ui) const BAND_ROW: f32 = 40.0;
pub(in crate::ui) const MENU_ROW: f32 = 32.0;
pub(in crate::ui) const LINE_ROW: f32 = 36.0;
/// The field a thickness of its own is typed in.
pub(in crate::ui) const THICKNESS_FIELD_WIDTH: f32 = 64.0;
pub(in crate::ui) const HEX_FIELD_WIDTH: f32 = 112.0;

/// The gap between the curated accents and Custom.
const CUSTOM_GAP: f32 = 16.0;

/// The accent swatches' cells, each a width and the gap before it: the
/// curated accents in one width for their widest name, then Custom in its
/// own, in `catalog`'s language.
pub(in crate::ui) fn accent_cells(
    measure: &dyn Fn(&str) -> f32,
    catalog: &Catalog,
) -> Vec<(f32, f32)> {
    let widest = ACCENTS
        .iter()
        .map(|(_, _, name)| measure(catalog.text(*name)))
        .fold(0.0, f32::max);
    let curated = swatch_cell_width(widest);
    let custom = swatch_cell_width(measure(catalog.text(copy::CUSTOM_SWATCH)));
    (0..ACCENTS.len())
        .map(|index| (curated, if index == 0 { 0.0 } else { SWATCH_GAP }))
        .chain([(custom, CUSTOM_GAP)])
        .collect()
}

/// The thickness unit after its field, with the gap before it.
pub(in crate::ui) fn unit_width(
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> f32 {
    (6.0 + measure(catalog.text(copy::UNIT_DIP), TextStyle::Caption)).ceil()
}

/// The hotkey well's width: its prompt, its empty line, the widest chord
/// that can be recorded, and the most modifiers held while recording.
pub(in crate::ui) fn hotkey_well_width(
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> f32 {
    let names = |keys: [crate::locale::TextKey; 4]| keys.map(|key| catalog.text(key));
    let widest_chord = names([
        copy::KEY_CTRL,
        copy::KEY_ALT,
        copy::KEY_SHIFT,
        copy::KEY_SPACE,
    ]);
    let all_held = names([
        copy::KEY_CTRL,
        copy::KEY_ALT,
        copy::KEY_SHIFT,
        copy::KEY_WIN,
    ]);
    well_width(
        measure,
        &[
            catalog.text(copy::RECORDING_PROMPT),
            catalog.text(copy::NO_SHORTCUT),
        ],
        &[&widest_chord, &all_held],
    )
}

/// Between a hotkey row's well and buttons, and between their lines when
/// they wrap.
pub(in crate::ui) const HOTKEY_GAP: f32 = 8.0;

/// The widths of a hotkey row's parts in order: the well, Change, Clear,
/// and Try it for Start's.
pub(in crate::ui) fn hotkey_parts(
    id: RowId,
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> Vec<f32> {
    let button = |label| (measure(catalog.text(label), TextStyle::Caption) + 16.0).ceil();
    let mut parts = vec![
        hotkey_well_width(measure, catalog),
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
    catalog: &Catalog,
) -> ControlSize {
    let button = |label, small: bool| {
        let padding = if small { 8.0 } else { 12.0 };
        (measure(catalog.text(label), TextStyle::Caption) + padding * 2.0).ceil()
    };
    let wide = |height: f32| ControlSize {
        width: room,
        height,
        forced_wide: true,
    };
    let editor = super::account_rows::account_control_size(spec, measure, catalog)
        .or_else(|| super::editor::editor_control_size(&model.editor, spec, room, measure, catalog))
        .or_else(|| super::colours::colours_control_size(model, spec, room, measure, catalog))
        .or_else(|| super::editor::hive_editor::hive_control_size(model, spec, room, measure, catalog))
        .or_else(|| super::status_page::status_control_size(model, spec, room, measure, catalog))
        .or_else(|| super::shortcut_list::keys_control_size(model, spec, room, measure, catalog));
    if let Some(editor) = editor {
        return editor;
    }
    match spec.control {
        Control::Segmented(labels) | Control::Toggles(labels) => {
            let widths: Vec<f32> = option_names(model, spec.id, labels, catalog)
                .iter()
                .map(|name| measure(name, TextStyle::Body))
                .collect();
            let field = if spec.id == RowId::Thickness && custom_thickness(model).is_some() {
                8.0 + THICKNESS_FIELD_WIDTH + unit_width(measure, catalog)
            } else if spec.id == RowId::Countdown && super::snap_rows::countdown_field_shown(model) {
                super::snap_field::field_room(&|text, style| measure(text, style))
            } else {
                0.0
            };
            let (width, height) = segmented_size(&widths, room - field);
            size(width + field, height)
        }
        // Turning Hexboard on asks in place of its switch.
        Control::Switch if confirming => wide(20.0 + 8.0 + BUTTON_HEIGHT),
        Control::Switch => size(SWITCH_WIDTH, SWITCH_HEIGHT),
        Control::Checkbox => size(CHECKBOX_SIDE, CHECKBOX_SIDE),
        Control::Swatches => {
            let cells = accent_cells(&|text| measure(text, TextStyle::Caption), catalog);
            let (width, height) = swatches_size(&cells, room);
            size(width, height)
        }
        Control::HexField => size(HEX_FIELD_WIDTH, FIELD_HEIGHT),
        Control::Hotkey => {
            let parts = hotkey_parts(spec.id, measure, catalog);
            let lines = flow(&parts, HOTKEY_GAP, room);
            let count = lines.len().max(1) as f32;
            let height = count * WELL_HEIGHT + (count - 1.0) * HOTKEY_GAP;
            size(widest_line(&parts, HOTKEY_GAP, &lines), height)
        }
        Control::BandList => {
            let menu = if band_menu {
                super::band_menu::band_menu_height(model) + 8.0
            } else {
                0.0
            };
            wide(model.band.len() as f32 * BAND_ROW + 8.0 + BUTTON_HEIGHT + menu)
        }
        Control::Button(label) => size(button(label, false), BUTTON_HEIGHT),
        Control::Note => size(0.0, 0.0),
        Control::Updates => size(super::update_page::buttons_width(model, measure, catalog), BUTTON_HEIGHT),
        Control::Value => {
            let words = measure(&row_value(spec.id, model, catalog), value_style(spec.id)).ceil();
            let (width, height) = clipboard_size(spec.id, words, VALUE_HEIGHT);
            size(width, height)
        }
        Control::Door(_) => size(12.0, 12.0),
        Control::Lines => wide(line_count(model, spec.id).max(1) as f32 * LINE_ROW),
        Control::Confirm(_) if confirming => wide(20.0 + 8.0 + BUTTON_HEIGHT),
        Control::Confirm(label) => size(button(label, false), BUTTON_HEIGHT),
        Control::Languages => wide(language_count() as f32 * LINE_ROW),
        Control::Shells => wide((model.terminal.lines.len() + 1) as f32 * LINE_ROW),
        Control::Radio(labels) => {
            let body = |text: &str| measure(text, TextStyle::Body);
            let height = option_names(model, spec.id, labels, catalog)
                .iter()
                .map(|name| option_height(option_lines(&body, name, room).len()))
                .sum();
            wide(height)
        }
        Control::ScreenMap => wide(MAP_HEIGHT + MAP_GAP + BUTTON_HEIGHT),
        // A settings row's text field (the apps that keep the Windows key).
        Control::TextField if spec.id == RowId::LeaveWinKeyTo => wide(FIELD_HEIGHT),
        // The editors' controls are sized by `editor_control_size` above.
        Control::TextField
        | Control::PathField(_)
        | Control::Choices
        | Control::StepHead
        | Control::StepActions
        | Control::KindChips
        | Control::ZonePicker
        | Control::LayoutStage
        | Control::Theme
        | Control::HiveEditor
        | Control::Keys
        | Control::Ring
        | Control::ModuleCards
        | Control::Status => size(0.0, 0.0),
        Control::AccountLayouts => super::account_layout_row::control_size(model, room, measure, catalog),
        Control::DockRooms => super::dock_room_row::control_size(room, measure, catalog),
        Control::Pictures(labels) => super::pictures::cards_size(model, (spec.id, labels), room, measure, catalog),
        Control::PictureKeys(labels) => super::pictures::keys_size((spec.id, labels), measure, catalog),
        Control::EdgeCross => {
            let measure = |text: &str| measure(text, TextStyle::Caption);
            let side = |edge| catalog.text(edge_name(edge));
            let width = cross_width(&measure, side(DockEdge::Left), side(DockEdge::Right));
            size(width, CROSS_HEIGHT)
        }
    }
}

/// How many choices the Language row lists: Windows', then each language.
pub(in crate::ui) fn language_count() -> usize {
    1 + crate::locale::offered_languages().count()
}

/// How many lines a list row shows.
pub(in crate::ui) fn line_count(model: &SettingsModel, id: RowId) -> usize {
    match id {
        RowId::Locks => model.settings.locks().len(),
        RowId::Folders => model.folders.len(),
        RowId::NotConnected => model.remembered.len(),
        RowId::ExportParts => model.export_review.as_ref().map_or(0, |review| review.parts.len()),
        RowId::ExportLines => model.export_review.as_ref().map_or(0, |review| review.lines.len()),
        RowId::ImportLines => model.import_preview.as_ref().map_or(0, |preview| preview.lines.len()),
        _ => super::module_rows::line_count(model, id),
    }
}
