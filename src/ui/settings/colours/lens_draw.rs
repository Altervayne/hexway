//! The lens's colour, drawn: eight colours to start from and the `#RRGGBB`
//! field on one line (the field on its own under them where the row is
//! narrow), the three sliders, and a line that says when the lens is drawn a
//! little lighter or darker than picked, else which way the text on it runs.
//! The field and the sliders keep the colour as picked.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::control_size::{ControlSize, HEX_FIELD_WIDTH};
use super::super::copy;
use super::super::model::SettingsModel;
use super::super::outcome::SettingsOutcome;
use super::super::rows::RowId;
use super::super::target::Target;
use super::Seed;
use super::seed_sliders::SLIDERS_HEIGHT;
use crate::config::{HexColour, MaterialToken, SettingKey};
use crate::locale::{Catalog, TextKey};
use crate::render::theme::{Palette, Rgb8, glass_lens};
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::{FIELD_HEIGHT, wrap};

/// The colours offered beside the field.
pub(super) const LENS_SWATCHES: [Rgb8; 8] = [
    Rgb8::new(0xF2, 0x8C, 0x28),
    Rgb8::new(0xF4, 0xC9, 0x5D),
    Rgb8::new(0x3F, 0xA6, 0x6B),
    Rgb8::new(0x2F, 0x6F, 0xE0),
    Rgb8::new(0x8A, 0x5C, 0xF0),
    Rgb8::new(0xE4, 0x5C, 0x8C),
    Rgb8::new(0xF3, 0xEB, 0xDD),
    Rgb8::new(0x1E, 0x24, 0x33),
];
const SWATCH: f32 = 24.0;
const SWATCH_GAP: f32 = 8.0;
const SWATCHES_WIDTH: f32 = LENS_SWATCHES.len() as f32 * (SWATCH + SWATCH_GAP) - SWATCH_GAP;
/// A chosen swatch's rings stand this far out of it.
const RINGS: f32 = 4.0;
const LINE_GAP: f32 = 8.0;
/// The state line's mark, its lines, and what every one of them needs.
const MARK_ROOM: f32 = 20.0;
const STATE_LINE: f32 = 16.0;
const STATES: [TextKey; 4] = [copy::LENS_LIGHTER, copy::LENS_DARKER, copy::LENS_DARK_TEXT, copy::LENS_LIGHT_TEXT];

/// The swatch the lens's colour is, when it is one.
pub(in crate::ui) fn lens_swatch_chosen(model: &SettingsModel) -> Option<usize> {
    let colour = Seed::Lens.shown(model);
    LENS_SWATCHES.iter().position(|swatch| *swatch == colour)
}

fn rgb(colour: HexColour) -> Rgb8 {
    Rgb8::new(colour.red, colour.green, colour.blue)
}

/// Where the field stands under the control's top, and how tall the lines
/// over the sliders are together, in a row `room` wide.
fn head(room: f32) -> (f32, f32) {
    let one_line = SWATCHES_WIDTH + LINE_GAP * 2.0 + HEX_FIELD_WIDTH <= room;
    let field_top = if one_line { 0.0 } else { FIELD_HEIGHT + LINE_GAP };
    (field_top, field_top + FIELD_HEIGHT + LINE_GAP)
}

/// The room of the longest state line, so nothing moves while a slider is
/// held.
fn state_height(room: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> f32 {
    let caption = |text: &str| measure(text, TextStyle::Caption);
    let lines = STATES.map(|key| wrap(&caption, catalog.text(key), room - MARK_ROOM).len());
    LINE_GAP + lines.into_iter().max().unwrap_or(1) as f32 * STATE_LINE
}

/// The room the lens's colour takes; none while another material is chosen.
pub(super) fn lens_size(model: &SettingsModel, room: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> ControlSize {
    if model.settings.look.glass.material != MaterialToken::Lens {
        return ControlSize { width: 0.0, height: 0.0, forced_wide: false };
    }
    let height = RINGS + head(room).1 + SLIDERS_HEIGHT + state_height(room, measure, catalog);
    ControlSize { width: room, height, forced_wide: true }
}

/// What the state line says of a lens picked as `picked`, whose text is `ink`.
pub(super) fn lens_state(picked: Rgb8, ink: Rgb8) -> TextKey {
    let drawn = glass_lens(picked);
    let light = |colour: Rgb8| colour.to_hsl().lightness;
    match drawn == picked {
        false if light(drawn) > light(picked) => copy::LENS_LIGHTER,
        false => copy::LENS_DARKER,
        true if light(ink) < 0.5 => copy::LENS_DARK_TEXT,
        true => copy::LENS_LIGHT_TEXT,
    }
}

impl SettingsView {
    /// Take the swatch at `index` for the lens's colour.
    pub(super) fn choose_lens_swatch(&mut self, index: usize) -> SettingsOutcome {
        let Some(&colour) = LENS_SWATCHES.get(index) else {
            return SettingsOutcome::unchanged();
        };
        let glass = &self.model.settings.look.glass;
        if self.model.settings.is_locked(SettingKey::LensColour) || glass.material != MaterialToken::Lens {
            return SettingsOutcome::unchanged();
        }
        if rgb(glass.lens_colour) == colour {
            return SettingsOutcome::redraw(true);
        }
        self.commit_edits(Seed::Lens.edit(colour), Some(RowId::Seed(Seed::Lens)))
    }

    /// Draw the lens's colour in `bounds`.
    pub(super) fn draw_lens(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let Some(glass) = self.model.colours.glass.filter(|_| bounds.height() > 0.0) else {
            return Ok(());
        };
        let area = LogicalRect { top: bounds.top + RINGS, ..bounds };
        let (values, colour) = self.seed_values(Seed::Lens);
        self.draw_lens_swatches(context, palette, area, (colour, disabled))?;
        let (field_top, sliders_top) = head(area.width());
        let field_left = if field_top > 0.0 { area.left } else { area.right - HEX_FIELD_WIDTH };
        let field = LogicalRect {
            left: field_left,
            top: area.top + field_top,
            right: field_left + HEX_FIELD_WIDTH,
            bottom: area.top + field_top + FIELD_HEIGHT,
        };
        self.draw_seed_field(context, palette, (Seed::Lens, field), disabled)?;
        let sliders = LogicalRect { top: area.top + sliders_top, bottom: area.top + sliders_top + SLIDERS_HEIGHT, ..area };
        self.draw_seed_sliders(context, palette, (Seed::Lens, values), sliders, disabled)?;
        let ink = Rgb8::from_color(glass.samples[2].bar.text_primary);
        let words = self.catalog.text(lens_state(colour, ink));
        let caption = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let lines = wrap(&caption, words, area.width() - MARK_ROOM);
        for (index, words) in lines.iter().enumerate() {
            let top = sliders.bottom + LINE_GAP + index as f32 * STATE_LINE;
            let line = LogicalRect { left: area.left + MARK_ROOM, top, bottom: top + STATE_LINE, ..area };
            if index == 0 {
                self.draw_reason_mark(context, palette, LogicalRect { left: area.left, ..line })?;
            }
            let ink = if disabled { palette.text_disabled } else { palette.text_secondary };
            context.draw_text(words, TextStyle::Caption, line, ink, TextAlignment::Leading)?;
        }
        Ok(())
    }

    fn draw_lens_swatches(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        area: LogicalRect,
        (colour, disabled): (Rgb8, bool),
    ) -> Result<(), RenderError> {
        for (index, swatch) in LENS_SWATCHES.into_iter().enumerate() {
            let left = area.left + index as f32 * (SWATCH + SWATCH_GAP);
            let top = area.top + (FIELD_HEIGHT - SWATCH) / 2.0;
            let around = |by: f32| Shape::RoundedRect {
                bounds: LogicalRect { left: left - by, top: top - by, right: left + SWATCH + by, bottom: top + SWATCH + by },
                radius: SWATCH / 2.0 + by,
            };
            let target = Target::Segment(RowId::Seed(Seed::Lens), index);
            context.fill_shape(&around(0.0), Fill::Solid(swatch.to_color()))?;
            if disabled {
                context.fill_shape(&around(0.0), Fill::Solid(palette.surface_raised.with_alpha(0.6)))?;
            }
            let (chosen, hovered) = (swatch == colour, !disabled && self.hover == Some(target));
            context.outline_shape(&around(0.0), if hovered { palette.text_secondary } else { palette.stroke_strong })?;
            if self.shows_focus(target) {
                context.stroke_shape(&around(3.0), 2.0, palette.accent)?;
            } else if chosen {
                context.stroke_shape(&around(3.0), 2.0, if disabled { palette.text_disabled } else { palette.text_primary })?;
            }
            if !disabled {
                let reach = LogicalRect { left: left - 4.0, top: area.top, right: left + SWATCH + 4.0, bottom: area.top + FIELD_HEIGHT };
                self.hits.push((reach, target));
            }
        }
        Ok(())
    }
}
