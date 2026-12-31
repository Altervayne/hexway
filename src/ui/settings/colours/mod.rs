//! The colours: the Colours page, a page the rail does not list, reached
//! from Appearance and leading back to it, with the mode, the preview, the
//! three seeds on sliders, the checks, the tile and hive colours, saving the
//! look as a preset and the reset; and Appearance's surface families and the
//! person's own presets. The preview, the checks and the surface and text
//! seeds show the ground previewed: the live one, or the other once one of
//! its families is chosen. A slider shows its colour live while it is held,
//! through a draft the application draws and never writes, and writes once
//! when let go. The Start button's page, Appearance's other page, lives
//! beside it (`start_button`).

// Submodules.
mod checks_draw;
mod colours_model;
#[cfg(test)]
mod colours_tests;
#[cfg(test)]
mod ground_tests;
mod glass_rows;
mod lens_draw;
mod material_picture;
mod material_row;
mod notes;
mod preset_rows;
mod preview_draw;
mod remedy;
mod seed_draw;
mod seed_input;
mod seed_sliders;
mod seed_values;
mod start_button;
mod surface_row;
#[cfg(test)]
mod surface_row_tests;
mod swatch_draw;
mod verdict_draw;

// -- Crate Imports --
use super::copy;
use super::control_size::ControlSize;
use super::model::SettingsModel;
use super::pages::Page;
use super::rows::{Control, RowId, RowSpec, row};
use crate::config::SettingKey;
use crate::render::TextStyle;
use crate::render::theme::{Palette, Rgb8};

pub use colours_model::{ColoursModel, GlassLook, GroundVerdict};
pub(in crate::ui) use colours_model::{live_ground, preview_of, previewed_ground};
pub(in crate::ui) use glass_rows::{glass_reason, glass_revealer, solid_condition};
pub(in crate::ui) use lens_draw::lens_swatch_chosen;
pub(super) use material_picture::draw_material;
pub(in crate::ui) use material_row::{material_cells, material_chosen};
pub(in crate::ui) use notes::colour_note;
pub(in crate::ui) use remedy::{Remedy, accent_remedy, object_colour_remedy, refusals_of};
pub(in crate::ui) use seed_values::Seed;
#[cfg(test)]
pub(in crate::ui) use seed_values::refused_spans;
pub(in crate::ui) use start_button::{START_BUTTON_PAGE, filling, pictured, start_button_help};
pub(in crate::ui) use surface_row::{entry_ground, surface_edits, surfaces_chosen};

/// The rows of the Colours page. The seed rows of the ground not previewed
/// are left out (`row_rule`).
pub(in crate::ui) const COLOURS: &[RowSpec] = &[
    row(RowId::Mode, copy::MODE, Some(SettingKey::Mode), Control::Pictures(copy::MODE_CHOICES)),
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
    row(RowId::Seed(Seed::LightSurfaces), copy::SEED_SURFACES, Some(SettingKey::LightSurfaces), Control::Theme),
    row(RowId::Seed(Seed::LightText), copy::SEED_TEXT, Some(SettingKey::LightText), Control::Theme),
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
    LightSurfaces(Rgb8),
    LightText(Rgb8),
    Lens(Rgb8),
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
    /// What each slider's track refuses on glass, kept between frames.
    pub(in crate::ui) refused: [Option<seed_sliders::KeptSpans>; 3],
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
            refused: [const { None }; 3],
            start_button: start_button::StartButtonState::default(),
            typed: None,
        }
    }
}

/// The rows of `page` with the model's own: the person's presets after
/// Appearance's preset row, and the hive list and the open hive before the
/// Hives page's defaults.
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
        RowId::ThemePreview => wide(preview_draw::preview_height(room)),
        RowId::Material => wide(material_cells(live_ground(model), room, measure, catalog).height()),
        RowId::Seed(Seed::Lens) => lens_draw::lens_size(model, room, measure, catalog),
        RowId::Seed(seed) => wide(seed_draw::seed_height(seed, room, measure, catalog)),
        RowId::Surfaces => surface_row::surface_row_size(model, room, measure, catalog),
        RowId::ThemeChecks => wide(checks_draw::CHECKS_HEIGHT),
        RowId::ObjectColours => wide(swatch_draw::swatches_height(model, room)),
        RowId::UserPreset(_) => preset_rows::preset_row_size(room, measure, catalog),
        _ => return start_button::start_button_control_size(model, spec, room),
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
            RowId::ThemePreview => {
                self.draw_preview_chip(context, palette, row.label_box)?;
                let previewed = self.previewed_palette(palette);
                self.draw_preview(context, &previewed, bounds)?;
            }
            RowId::Surfaces => self.draw_surface_row(context, palette, row, bounds)?,
            RowId::Material => self.draw_materials(context, palette, bounds, row.text.disabled())?,
            RowId::Seed(Seed::Lens) => self.draw_lens(context, palette, bounds, row.text.disabled())?,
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

    /// The palette the colours preview, with the window drawn in `palette`:
    /// the window's own on the live ground, else the model's on the other.
    pub(in crate::ui) fn previewed_palette(&self, palette: &Palette) -> Palette {
        let ground = previewed_ground(&self.model);
        if ground == live_ground(&self.model) {
            *palette
        } else {
            *self.model.colours.palette_on(ground)
        }
    }

    /// Take both grounds' colours as a held slider draws them; the ground
    /// previewed stays.
    pub fn set_colours(&mut self, mut colours: ColoursModel) {
        colours.previewing = self.model.colours.previewing;
        self.model.colours = colours;
    }
}
