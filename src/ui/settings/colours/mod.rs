//! The colours: the Colours page, a page the rail does not list, reached
//! from Appearance and leading back to it, with the preview, the three seeds
//! on sliders, the checks, the tile and hive colours, saving the look as a
//! preset and the reset; and the person's own presets on Appearance. A
//! slider shows its colour live while it is held, through a draft the
//! application draws and never writes, and writes once when let go. The
//! Start button's page, Appearance's other page, lives beside it
//! (`start_button`).

// Submodules.
mod checks_draw;
#[cfg(test)]
mod colours_tests;
mod notes;
mod preset_rows;
mod preview_draw;
mod remedy;
mod seed_draw;
mod seed_input;
mod seed_values;
mod start_button;
mod swatch_draw;

// -- Crate Imports --
use super::copy;
use super::control_size::ControlSize;
use super::model::SettingsModel;
use super::pages::Page;
use super::rows::{Control, RowId, RowSpec, row};
use crate::render::TextStyle;
use crate::render::theme::Rgb8;

pub(in crate::ui) use notes::colour_note;
pub(in crate::ui) use remedy::{Remedy, accent_remedy, object_colour_remedy, refusals_of};
pub(in crate::ui) use seed_values::Seed;
pub(in crate::ui) use start_button::START_BUTTON_PAGE;

/// The rows of the Colours page.
pub(in crate::ui) const COLOURS: &[RowSpec] = &[
    row(
        RowId::ColoursBack,
        copy::COLOURS_BACK,
        None,
        Control::Button(copy::COLOURS_BACK_BUTTON),
    ),
    row(RowId::ThemePreview, copy::THEME_PREVIEW, None, Control::Theme),
    row(
        RowId::Seed(Seed::Accent),
        copy::SEED_ACCENT,
        Some(crate::config::SettingKey::Accent),
        Control::Theme,
    ),
    row(
        RowId::Seed(Seed::Surfaces),
        copy::SEED_SURFACES,
        Some(crate::config::SettingKey::Surfaces),
        Control::Theme,
    ),
    row(
        RowId::Seed(Seed::Text),
        copy::SEED_TEXT,
        Some(crate::config::SettingKey::Text),
        Control::Theme,
    ),
    row(RowId::ThemeChecks, copy::THEME_CHECKS, None, Control::Theme),
    row(
        RowId::ObjectColours,
        copy::OBJECT_COLOURS,
        Some(crate::config::SettingKey::ObjectColors),
        Control::Theme,
    ),
    row(
        RowId::AddObjectColour,
        copy::ADD_OBJECT_COLOUR,
        Some(crate::config::SettingKey::ObjectColors),
        Control::HexField,
    ),
    row(
        RowId::SavePreset,
        copy::SAVE_PRESET,
        None,
        Control::Button(copy::SAVE_PRESET_BUTTON),
    ),
    row(
        RowId::ResetColours,
        copy::RESET_COLOURS,
        None,
        Control::Button(copy::RESET_COLOURS_BUTTON),
    ),
];

/// A user preset's row on Appearance, by its place in the model's list.
pub(in crate::ui) const USER_PRESET: RowSpec =
    row(RowId::UserPreset(0), copy::USER_PRESET, None, Control::Theme);

/// The description of a row the model makes, by its id: a user preset's,
/// or one of the hive editor's.
pub(in crate::ui) fn model_spec(id: RowId) -> Option<RowSpec> {
    match id {
        RowId::UserPreset(index) => Some(RowSpec {
            id: RowId::UserPreset(index),
            ..USER_PRESET
        }),
        _ => super::editor::hive_editor::model_spec(id),
    }
}

/// A seed drawn while its slider is held, and never written: the
/// application draws every surface with it until the slider lets go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedDraft {
    Accent(Rgb8),
    Surfaces(Rgb8),
    Text(Rgb8),
}

/// A slider being held: its seed, its channel, and the three values it
/// holds, so a grey keeps its hue while it is dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct SeedDrag {
    pub(in crate::ui) seed: Seed,
    pub(in crate::ui) channel: usize,
    pub(in crate::ui) values: [f32; 3],
}

/// What the colours keep between frames: the slider held, each seed's
/// colour as last drawn, where a press on its track starts, the palette
/// the window was drawn in, whose surfaces the accent is weighed on, and
/// what a colour refused last offers instead.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct ColoursState {
    pub(in crate::ui) drag: Option<SeedDrag>,
    pub(in crate::ui) shown: Vec<(Seed, Rgb8)>,
    pub(in crate::ui) drawn: crate::render::theme::Palette,
    pub(in crate::ui) remedy: Option<Remedy>,
    /// The Start button page's own state.
    pub(in crate::ui) start_button: start_button::StartButtonState,
    /// What a colour field held when it was refused, shown while the
    /// refusal stands.
    pub(in crate::ui) typed: Option<(RowId, String)>,
}

impl Default for ColoursState {
    fn default() -> ColoursState {
        ColoursState {
            drag: None,
            shown: Vec::new(),
            drawn: crate::render::theme::Palette::CORRIDOR,
            remedy: None,
            start_button: start_button::StartButtonState::default(),
            typed: None,
        }
    }
}

/// The rows of `page` with the model's own: the person's presets after
/// Appearance's preset row, the hive list and the open hive before the
/// Hives page's defaults, and the hives' hotkeys on Keyboard.
pub(in crate::ui) fn with_model_rows(page: Page, model: &SettingsModel, mut specs: Vec<RowSpec>) -> Vec<RowSpec> {
    match page {
        Page::Appearance => {
            let at = specs
                .iter()
                .position(|spec| spec.id == RowId::Preset)
                .map_or(0, |index| index + 1);
            let presets = (0..model.user_presets.len()).map(|index| RowSpec {
                id: RowId::UserPreset(index),
                ..USER_PRESET
            });
            specs.splice(at..at, presets);
        }
        Page::Hives => {
            specs.splice(0..0, super::editor::hive_editor::hive_rows(model));
        }
        Page::Keyboard => specs.extend(
            (0..model.hive_hotkeys.len())
                .filter_map(|index| super::rows::spec_of(RowId::HiveHotkey(index))),
        ),
        Page::StartButton => start_button::shown_rows(model, &mut specs),
        _ => {}
    }
    specs
}

/// The room a colours control takes, or `None` for a row that is not one.
pub(in crate::ui) fn colours_control_size(
    model: &SettingsModel,
    spec: RowSpec,
    room: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &crate::locale::Catalog,
) -> Option<ControlSize> {
    let wide = |height: f32| ControlSize {
        width: room,
        height,
        forced_wide: true,
    };
    Some(match spec.id {
        RowId::ThemePreview => wide(preview_draw::PREVIEW_HEIGHT),
        RowId::Seed(_) => wide(seed_draw::SEED_HEIGHT),
        RowId::ThemeChecks => wide(checks_draw::CHECKS_HEIGHT),
        RowId::ObjectColours => wide(swatch_draw::swatches_height(model, room)),
        RowId::UserPreset(_) => preset_rows::preset_row_size(room, measure, catalog),
        _ => return start_button::start_button_control_size(spec, room),
    })
}

impl super::SettingsView {
    /// Draw `row`'s control when it is one of the colours'; returns whether
    /// it was.
    pub(in crate::ui) fn draw_colours_control(
        &mut self,
        context: &mut crate::render::RenderContext<'_>,
        palette: &crate::render::theme::Palette,
        row: &super::layout::RowLayout,
        bounds: crate::render::LogicalRect,
    ) -> Result<bool, crate::render::Error> {
        if row.spec.control != Control::Theme {
            return Ok(false);
        }
        match row.spec.id {
            RowId::ThemePreview => self.draw_preview(context, palette, bounds)?,
            RowId::Seed(seed) => self.draw_seed(context, palette, (seed, bounds), row.text.disabled())?,
            RowId::ThemeChecks => self.draw_checks(context, palette, bounds)?,
            RowId::ObjectColours => self.draw_object_colours(context, palette, bounds)?,
            RowId::UserPreset(index) => self.draw_preset_row(context, palette, (index, bounds))?,
            id => {
                let disabled = row.text.disabled();
                return self.draw_start_button_control(context, palette, (id, bounds), disabled);
            }
        }
        Ok(true)
    }
}
