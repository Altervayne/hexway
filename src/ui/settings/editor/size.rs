//! How much room the editors' own controls take: a text field, a path field
//! with its Browse button, a list, a step's glyph buttons, the kind chips,
//! the zone picker and the layout stage.

// -- Crate Imports --
use super::draw_choices::choice_height;
use super::draw_steps::{STEP_ACTIONS_HEIGHT, chips_size};
use super::step_head::step_head_width;
use super::draw_zones::{picker_height, stage_height};
use super::model::EditorModel;
use crate::locale::Catalog;
use crate::render::TextStyle;
use crate::ui::controls::{FIELD_HEIGHT, SMALL_BUTTON_HEIGHT};
use crate::ui::settings::control_size::ControlSize;
use crate::ui::settings::copy;
use crate::ui::settings::rows::{Control, RowId, RowSpec};

/// The widest a field is drawn, and the gap before its Browse button.
pub(in crate::ui) const FIELD_WIDTH: f32 = 300.0;
pub(in crate::ui) const BROWSE_GAP: f32 = 8.0;

/// The Browse button's width.
pub(in crate::ui) fn browse_width(
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> f32 {
    (measure(catalog.text(copy::BROWSE_BUTTON), TextStyle::Caption) + 16.0).ceil()
}

/// The room an editor control takes in `room`; `None` for another control.
pub(in crate::ui) fn editor_control_size(
    model: &EditorModel,
    spec: RowSpec,
    room: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> Option<ControlSize> {
    let size = |width: f32, height: f32| ControlSize {
        width: width.min(room),
        height,
        forced_wide: false,
    };
    let wide = |height: f32| ControlSize {
        width: room,
        height,
        forced_wide: true,
    };
    Some(match spec.control {
        // The apps that keep the Windows key are a settings row's list, laid
        // out with the window's other controls.
        Control::TextField if matches!(spec.id, RowId::LeaveWinKeyTo | RowId::AccountName) => return None,
        Control::TextField => size(FIELD_WIDTH, FIELD_HEIGHT),
        Control::PathField(_) => {
            let browse = browse_width(measure, catalog);
            size(
                FIELD_WIDTH + BROWSE_GAP + browse,
                FIELD_HEIGHT.max(SMALL_BUTTON_HEIGHT),
            )
        }
        Control::Choices if matches!(spec.id, RowId::Editor(_)) => {
            wide(choice_height(model, spec.id, &model.view.filter, catalog))
        }
        Control::StepHead => {
            let caption = |text: &str| measure(text, TextStyle::Caption);
            size(step_head_width(model, spec.id, &caption, catalog), 28.0)
        }
        Control::StepActions => wide(STEP_ACTIONS_HEIGHT),
        Control::KindChips => {
            let caption = |text: &str| measure(text, TextStyle::Caption);
            let reason = model.runnable_commands().is_empty();
            let (_, height) = chips_size(&caption, catalog, room, reason);
            wide(height)
        }
        Control::ZonePicker => {
            let caption = |text: &str| measure(text, TextStyle::Caption);
            wide(picker_height(&caption, catalog, room))
        }
        Control::LayoutStage => {
            let caption = |text: &str| measure(text, TextStyle::Caption);
            wide(stage_height(&caption, catalog, room))
        }
        _ => return None,
    })
}
