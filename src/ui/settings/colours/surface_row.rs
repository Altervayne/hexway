//! Appearance's surfaces row: the dark families, a rule, then the light
//! ones, each as three tones (its base, raised and control surfaces) with its
//! name under. A dark entry writes `surfaces`, a light one `light_surfaces`;
//! neither changes the mode, and choosing one previews its ground. The entry
//! ringed is the previewed ground's family. A lock on either key holds its
//! half alone.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::control_size::ControlSize;
use super::super::copy;
use super::super::layout::RowLayout;
use super::super::model::SettingsModel;
use super::super::rows::RowId;
use super::super::target::Target;
use super::super::values::choice_step;
use super::previewed_ground;
use crate::config::{Edit, LightFamilyToken, LightSurfaceSetting, SettingKey, SurfaceFamilyToken, SurfaceSetting};
use crate::locale::Catalog;
use crate::render::theme::{AccentChoice, AccentPreset, Ground, Palette, SurfaceChoice, SurfaceFamily, ThemeChoice};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextStyle};
use crate::ui::controls::{SWATCH_GAP, Swatch, SwatchFill, draw_swatches, swatch_cell_width, swatch_cells, swatches_size};
use crate::ui::copy::Phrase;

/// The dark families, then the light ones, in the row's order.
const DARK: [(SurfaceFamilyToken, SurfaceFamily); 3] = [
    (SurfaceFamilyToken::Warm, SurfaceFamily::Warm),
    (SurfaceFamilyToken::Graphite, SurfaceFamily::Graphite),
    (SurfaceFamilyToken::Void, SurfaceFamily::Void),
];
const LIGHT: [(LightFamilyToken, SurfaceFamily); 3] = [
    (LightFamilyToken::Parchment, SurfaceFamily::Parchment),
    (LightFamilyToken::Fog, SurfaceFamily::Fog),
    (LightFamilyToken::Daylight, SurfaceFamily::Daylight),
];
/// The gap between the dark half and the light one, the rule at its middle.
const HALVES_GAP: f32 = 25.0;
const RULE_HEIGHT: f32 = 34.0;

/// Each entry's cell width and the gap before it, measured in `catalog`.
fn cells(measure: &dyn Fn(&str) -> f32, catalog: &Catalog) -> Vec<(f32, f32)> {
    let widest = copy::SURFACE_FAMILIES
        .iter()
        .map(|name| measure(catalog.text(*name)))
        .fold(0.0, f32::max);
    let width = swatch_cell_width(widest);
    (0..copy::SURFACE_FAMILIES.len())
        .map(|index| {
            let gap = match index {
                0 => 0.0,
                _ if index == DARK.len() => HALVES_GAP,
                _ => SWATCH_GAP,
            };
            (width, gap)
        })
        .collect()
}

/// The room the row's entries take, flowing to further lines in a narrow
/// column.
pub(super) fn surface_row_size(
    room: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> ControlSize {
    let (width, height) = swatches_size(&cells(&|text| measure(text, TextStyle::Caption), catalog), room);
    ControlSize {
        width,
        height,
        forced_wide: false,
    }
}

/// The entry ringed: the previewed ground's family, or none for surfaces of
/// one's own.
pub(in crate::ui) fn surfaces_chosen(model: &SettingsModel) -> Option<usize> {
    let look = &model.settings.look;
    match previewed_ground(model) {
        Ground::Dark => match look.surfaces {
            SurfaceSetting::Family(family) => DARK.iter().position(|(token, _)| *token == family),
            SurfaceSetting::Custom(_) => None,
        },
        Ground::Light => match look.light_surfaces {
            LightSurfaceSetting::Family(family) => {
                LIGHT.iter().position(|(token, _)| *token == family).map(|index| DARK.len() + index)
            }
            LightSurfaceSetting::Custom(_) => None,
        },
    }
}

/// The ground entry `index` belongs to.
pub(in crate::ui) fn entry_ground(index: usize) -> Ground {
    if index < DARK.len() { Ground::Dark } else { Ground::Light }
}

/// The edit choosing entry `index` makes, and its words; `None` when its
/// ground already uses that family.
pub(in crate::ui) fn surface_edits(model: &SettingsModel, index: usize) -> Option<(Vec<Edit>, Phrase)> {
    let look = &model.settings.look;
    let edit = match DARK.get(index) {
        Some((token, _)) => {
            let surfaces = SurfaceSetting::Family(*token);
            (look.surfaces != surfaces).then_some(Edit::Surfaces(surfaces))?
        }
        None => {
            let (token, _) = LIGHT.get(index - DARK.len())?;
            let surfaces = LightSurfaceSetting::Family(*token);
            (look.light_surfaces != surfaces).then_some(Edit::LightSurfaces(surfaces))?
        }
    };
    let label = choice_step(copy::SURFACES_STEP).with_copy("choice", copy::SURFACE_FAMILIES[index]);
    Some((vec![edit], label))
}

/// A family's base, raised and control surfaces.
fn tones(family: SurfaceFamily) -> SwatchFill {
    let choice = ThemeChoice {
        accent: AccentChoice::Preset(AccentPreset::Corridor),
        ground: family.ground(),
        surfaces: SurfaceChoice::Family(family),
        text: None,
    };
    let (palette, _) = Palette::resolve(&choice);
    SwatchFill::Tones([palette.surface_base, palette.surface_raised, palette.surface_control])
}

impl SettingsView {
    /// Draw the surfaces row's entries in `bounds`.
    pub(super) fn draw_surface_row(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let catalog = self.catalog;
        let measure = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let placed = swatch_cells((bounds.left, bounds.top), &cells(&measure, catalog), bounds.width());
        let families = DARK.iter().map(|(_, family)| *family).chain(LIGHT.iter().map(|(_, family)| *family));
        let swatches: Vec<Swatch<'_>> = families
            .zip(copy::SURFACE_FAMILIES)
            .map(|(family, name)| Swatch { name: catalog.text(name), fill: tones(family) })
            .collect();
        let hovered = match self.hover {
            Some(Target::Segment(RowId::Surfaces, index)) => Some(index),
            _ => None,
        };
        let chosen = surfaces_chosen(&self.model);
        let light_locked = self.model.settings.is_locked(SettingKey::LightSurfaces);
        let halves = [
            (0..DARK.len(), row.text.disabled()),
            (DARK.len()..swatches.len(), row.text.held || light_locked),
        ];
        for (range, disabled) in halves {
            let start = range.start;
            let within = |index: Option<usize>| index.filter(|index| range.contains(index)).map(|index| index - start);
            let (cells, entries) = (&placed[range.clone()], &swatches[range.clone()]);
            draw_swatches(context, palette, cells, entries, within(chosen), within(hovered), disabled)?;
            for (index, cell) in range.clone().zip(cells) {
                let target = Target::Segment(RowId::Surfaces, index);
                if self.shows_focus(target) {
                    crate::ui::controls::draw_focus_ring(context, palette, self.style, *cell, 6.0)?;
                }
                if !disabled {
                    self.hits.push((*cell, target));
                }
            }
        }
        let (last_dark, first_light) = (placed[DARK.len() - 1], placed[DARK.len()]);
        if last_dark.top == first_light.top {
            let middle = ((last_dark.right + first_light.left) / 2.0).floor();
            let rule = LogicalRect {
                left: middle,
                top: first_light.top + 2.0,
                right: middle + 1.0,
                bottom: first_light.top + 2.0 + RULE_HEIGHT,
            };
            context.fill_rect(rule, palette.stroke_subtle)?;
        }
        Ok(())
    }
}
