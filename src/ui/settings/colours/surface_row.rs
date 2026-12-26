//! Appearance's surfaces row: the dark families, a rule, then the light
//! ones, each as three tones (its base, raised and control surfaces) with its
//! name under. A preset that brings a colour of its own stands after each
//! ground's families, under its name; choosing it leaves the ground to the
//! preset. A dark entry writes `surfaces`, a light one `light_surfaces`;
//! neither changes the mode, and choosing one previews its ground. The entry
//! ringed is the previewed ground's. A lock on either key holds its half
//! alone.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::control_size::ControlSize;
use super::super::copy;
use super::super::layout::RowLayout;
use super::super::model::SettingsModel;
use super::super::pictures::preset_in_use;
use super::super::rows::RowId;
use super::super::target::Target;
use super::super::values::choice_step;
use super::previewed_ground;
use crate::config::{Edit, HexColour, LightFamilyToken, LightSurfaceSetting, SettingKey, SurfaceFamilyToken, SurfaceSetting};
use crate::locale::Catalog;
use crate::render::theme::{AccentChoice, AccentPreset, Ground, Palette, Rgb8, SurfaceChoice, SurfaceFamily, ThemeChoice};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextStyle};
use crate::ui::controls::{SWATCH_GAP, Swatch, SwatchFill, draw_swatches, swatch_cell_width, swatch_cells};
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
/// The widest the name of a preset makes its cell; a longer one is cut short.
const WIDEST_PRESET: f32 = 104.0;

/// The surfaces an entry stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Surfaces {
    Dark(SurfaceSetting),
    Light(LightSurfaceSetting),
}

/// One entry: its surfaces, what they are drawn from, and its family's place
/// among the names, none for the preset's own.
struct Entry {
    surfaces: Surfaces,
    choice: SurfaceChoice,
    family: Option<usize>,
}

impl Entry {
    fn ground(&self) -> Ground {
        match self.surfaces {
            Surfaces::Dark(_) => Ground::Dark,
            Surfaces::Light(_) => Ground::Light,
        }
    }

    /// Whether its ground is drawn on it.
    fn is_used(&self, model: &SettingsModel) -> bool {
        let look = &model.settings.look;
        match self.surfaces {
            Surfaces::Dark(surfaces) => look.surfaces == surfaces,
            Surfaces::Light(surfaces) => look.light_surfaces == surfaces,
        }
    }

    fn name(&self, model: &SettingsModel, catalog: &Catalog) -> String {
        match self.family {
            Some(at) => catalog.text(copy::SURFACE_FAMILIES[at]).to_owned(),
            None => preset_in_use(model, catalog),
        }
    }
}

/// The row's entries, in its order.
fn entries(model: &SettingsModel) -> Vec<Entry> {
    let seed = |colour: HexColour| SurfaceChoice::Seed(Rgb8::new(colour.red, colour.green, colour.blue));
    let (dark, light) = model.settings.look.preset_surfaces(&model.user_presets);
    let mut entries: Vec<Entry> = Vec::new();
    for (at, (token, family)) in DARK.into_iter().enumerate() {
        let surfaces = Surfaces::Dark(SurfaceSetting::Family(token));
        entries.push(Entry { surfaces, choice: SurfaceChoice::Family(family), family: Some(at) });
    }
    if let SurfaceSetting::Custom(colour) = dark {
        entries.push(Entry { surfaces: Surfaces::Dark(dark), choice: seed(colour), family: None });
    }
    for (at, (token, family)) in LIGHT.into_iter().enumerate() {
        let surfaces = Surfaces::Light(LightSurfaceSetting::Family(token));
        entries.push(Entry { surfaces, choice: SurfaceChoice::Family(family), family: Some(DARK.len() + at) });
    }
    if let LightSurfaceSetting::Custom(colour) = light {
        entries.push(Entry { surfaces: Surfaces::Light(light), choice: seed(colour), family: None });
    }
    entries
}

/// Each entry's cell width and the gap before it, for its name in `names`:
/// the families share the widest one's.
fn cells(entries: &[Entry], names: &[String], measure: &dyn Fn(&str) -> f32) -> Vec<(f32, f32)> {
    let named = |entry: &Entry| entry.family.is_some();
    let families = entries.iter().zip(names).filter(|(entry, _)| named(entry));
    let width = swatch_cell_width(families.map(|(_, name)| measure(name)).fold(0.0, f32::max));
    let mut before = None;
    let mut cells = Vec::with_capacity(entries.len());
    for (entry, name) in entries.iter().zip(names) {
        let gap = match before {
            None => 0.0,
            Some(ground) if ground != entry.ground() => HALVES_GAP,
            Some(_) => SWATCH_GAP,
        };
        before = Some(entry.ground());
        let own = || swatch_cell_width(measure(name)).clamp(width, WIDEST_PRESET.max(width));
        cells.push((if named(entry) { width } else { own() }, gap));
    }
    cells
}

/// Where the entries stand from `corner` in `room` of width: in one line, or
/// the light half under the dark one, each flowing on in a narrow column.
fn placed(entries: &[Entry], cells: &[(f32, f32)], (left, top): (f32, f32), room: f32) -> Vec<LogicalRect> {
    let light = entries.iter().position(|entry| entry.ground() == Ground::Light).unwrap_or(entries.len());
    let line: f32 = cells.iter().map(|(width, gap)| width + gap).sum();
    if line <= room {
        return swatch_cells((left, top), cells, room);
    }
    let mut placed = swatch_cells((left, top), &cells[..light], room);
    let below = placed.last().map_or(top, |last| last.bottom + SWATCH_GAP);
    placed.extend(swatch_cells((left, below), &cells[light..], room));
    placed
}

/// The room the row's entries take.
pub(super) fn surface_row_size(
    model: &SettingsModel,
    room: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> ControlSize {
    let entries = entries(model);
    let names: Vec<String> = entries.iter().map(|entry| entry.name(model, catalog)).collect();
    let cells = cells(&entries, &names, &|text| measure(text, TextStyle::Caption));
    let placed = placed(&entries, &cells, (0.0, 0.0), room);
    let furthest = |edge: fn(&LogicalRect) -> f32| placed.iter().map(edge).fold(0.0, f32::max);
    ControlSize {
        width: furthest(|cell| cell.right),
        height: furthest(|cell| cell.bottom),
        forced_wide: false,
    }
}

/// The entry ringed: the one the previewed ground is drawn on, or none for
/// surfaces of the person's own.
pub(in crate::ui) fn surfaces_chosen(model: &SettingsModel) -> Option<usize> {
    let ground = previewed_ground(model);
    entries(model).iter().position(|entry| entry.ground() == ground && entry.is_used(model))
}

/// The ground entry `index` belongs to.
pub(in crate::ui) fn entry_ground(model: &SettingsModel, index: usize) -> Ground {
    entries(model).get(index).map_or(Ground::Dark, Entry::ground)
}

/// The edit choosing entry `index` makes, and its words; `None` when its
/// ground is drawn on it already. The preset's own takes out what is over it.
pub(in crate::ui) fn surface_edits(model: &SettingsModel, index: usize, catalog: &Catalog) -> Option<(Vec<Edit>, Phrase)> {
    let entry = entries(model).into_iter().nth(index).filter(|entry| !entry.is_used(model))?;
    let label = choice_step(copy::SURFACES_STEP);
    let label = match entry.family {
        Some(at) => label.with_copy("choice", copy::SURFACE_FAMILIES[at]),
        None => label.with("choice", entry.name(model, catalog)),
    };
    let edit = match (entry.surfaces, entry.family) {
        (Surfaces::Dark(surfaces), Some(_)) => Edit::Surfaces(surfaces),
        (Surfaces::Light(surfaces), Some(_)) => Edit::LightSurfaces(surfaces),
        (Surfaces::Dark(_), None) => Edit::Unset(SettingKey::Surfaces),
        (Surfaces::Light(_), None) => Edit::Unset(SettingKey::LightSurfaces),
    };
    Some((vec![edit], label))
}

/// An entry's base, raised and control surfaces.
fn tones(entry: &Entry) -> SwatchFill {
    let choice = ThemeChoice {
        accent: AccentChoice::Preset(AccentPreset::Corridor),
        ground: entry.ground(),
        surfaces: entry.choice,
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
        let entries = entries(&self.model);
        let names: Vec<String> = entries.iter().map(|entry| entry.name(&self.model, catalog)).collect();
        let placed = placed(&entries, &cells(&entries, &names, &measure), (bounds.left, bounds.top), bounds.width());
        let swatches: Vec<Swatch<'_>> = entries.iter().zip(&names).map(|(entry, name)| Swatch { name, fill: tones(entry) }).collect();
        let light = entries.iter().position(|entry| entry.ground() == Ground::Light).unwrap_or(entries.len());
        let hovered = match self.hover {
            Some(Target::Segment(RowId::Surfaces, index)) => Some(index),
            _ => None,
        };
        let chosen = surfaces_chosen(&self.model);
        let light_locked = self.model.settings.is_locked(SettingKey::LightSurfaces);
        let halves = [
            (0..light, row.text.disabled()),
            (light..swatches.len(), row.text.held || light_locked),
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
        let (last_dark, first_light) = (placed[light - 1], placed[light]);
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
