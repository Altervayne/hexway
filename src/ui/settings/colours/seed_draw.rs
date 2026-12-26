//! A seed's row, drawn: the seed as a hexagon and its `#RRGGBB` field, then
//! its three sliders, each with its channel's name and value, and under the
//! accent's a line when part of a track is out of reach, wrapped where the
//! row is narrow, then the accent's verdict on both grounds. The row keeps
//! its height whether that line shows or not, so nothing moves under the
//! pointer while a thumb is dragged.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::control_size::HEX_FIELD_WIDTH;
use super::super::copy;
use super::super::model::SettingsModel;
use super::Seed;
use super::seed_sliders::{NAME_WIDTH, SLIDERS_HEIGHT};
use super::verdict_draw::VERDICTS_HEIGHT;
use crate::config::{AccentSeed, HexColour, LightSurfaceSetting, SurfaceSetting};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::controls::{FIELD_HEIGHT, wrap};

/// The gap under the head.
const HEAD_GAP: f32 = 8.0;
/// The stop line's padding and each of its lines.
const STOP_PADDING: f32 = 2.0;
const STOP_LINE: f32 = 16.0;
/// The stop line's words in `catalog`, wrapped past the channel names in a
/// row `room` wide.
fn stop_lines(room: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> Vec<String> {
    let caption = |text: &str| measure(text, TextStyle::Caption);
    wrap(&caption, catalog.text(copy::SEED_STOPPED), (room - NAME_WIDTH).max(80.0))
}

/// Where the stop line starts under the head and the three sliders.
const STOPS_TOP: f32 = FIELD_HEIGHT + HEAD_GAP + SLIDERS_HEIGHT;

/// The stop line's whole height in a row `room` wide.
fn stops_height(room: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> f32 {
    stop_lines(room, measure, catalog).len() as f32 * STOP_LINE + STOP_PADDING * 2.0
}

/// `seed`'s row's whole height in a row `room` wide: the accent's carries
/// its verdict on both grounds under the stop line.
pub(super) fn seed_height(seed: Seed, room: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> f32 {
    let verdicts = if seed == Seed::Accent { VERDICTS_HEIGHT } else { 0.0 };
    STOPS_TOP + stops_height(room, measure, catalog) + verdicts
}

/// What a seed's field holds at rest: the value the file sets, or nothing
/// when it sets none of its own.
pub(in crate::ui) fn seed_text(model: &SettingsModel, seed: Seed) -> String {
    let look = &model.settings.look;
    let colour = |colour: Option<HexColour>| colour.map(|colour| colour.canonical_text()).unwrap_or_default();
    match seed {
        Seed::Accent => match look.accent {
            custom @ AccentSeed::Custom { .. } => custom.canonical_text(),
            AccentSeed::Curated(_) => String::new(),
        },
        Seed::Surfaces => match look.surfaces {
            SurfaceSetting::Custom(colour) => colour.canonical_text(),
            SurfaceSetting::Family(_) => String::new(),
        },
        Seed::Text => colour(look.text),
        Seed::LightSurfaces => match look.light_surfaces {
            LightSurfaceSetting::Custom(colour) => colour.canonical_text(),
            LightSurfaceSetting::Family(_) => String::new(),
        },
        Seed::LightText => colour(look.light_text),
        Seed::Lens => look.glass.lens_colour.canonical_text(),
    }
}

impl SettingsView {
    /// Draw `seed`'s row control in `bounds`.
    pub(super) fn draw_seed(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (seed, bounds): (Seed, LogicalRect),
        disabled: bool,
    ) -> Result<(), RenderError> {
        let (values, colour) = self.seed_values(seed);
        let swatch = Shape::Hexagon {
            bounds: LogicalRect {
                left: bounds.left,
                top: bounds.top + 4.0,
                right: bounds.left + 28.0,
                bottom: bounds.top + 28.0,
            },
            point_depth: 7.0,
            axis: ShapeAxis::Horizontal,
        };
        context.fill_shape(&swatch, Fill::Solid(colour.to_color()))?;
        context.outline_shape(&swatch, palette.stroke_strong)?;
        let field = LogicalRect {
            left: bounds.left + 40.0,
            top: bounds.top,
            right: bounds.left + 40.0 + HEX_FIELD_WIDTH,
            bottom: bounds.top + FIELD_HEIGHT,
        };
        self.draw_seed_field(context, palette, (seed, field), disabled)?;
        let sliders_top = field.bottom + HEAD_GAP;
        let sliders = LogicalRect { top: sliders_top, bottom: sliders_top + SLIDERS_HEIGHT, ..bounds };
        let stopped = self.draw_seed_sliders(context, palette, (seed, values), sliders, disabled)?;
        let measure = |text: &str, style| context.measure_text(text, style).width;
        let stops = stops_height(bounds.width(), &measure, self.catalog);
        if seed == Seed::Accent {
            let verdicts = LogicalRect {
                top: bounds.top + STOPS_TOP + stops,
                bottom: bounds.top + STOPS_TOP + stops + VERDICTS_HEIGHT,
                ..bounds
            };
            self.draw_verdicts(context, palette, verdicts)?;
        }
        if stopped {
            let measure = |text: &str, style| context.measure_text(text, style).width;
            let lines = stop_lines(bounds.width(), &measure, self.catalog);
            let top = sliders.bottom + STOP_PADDING;
            for (index, words) in lines.iter().enumerate() {
                let line = LogicalRect {
                    left: bounds.left + NAME_WIDTH,
                    top: top + index as f32 * STOP_LINE,
                    bottom: top + (index + 1) as f32 * STOP_LINE,
                    ..bounds
                };
                context.draw_text(words, TextStyle::Caption, line, palette.text_secondary, TextAlignment::Leading)?;
            }
        }
        Ok(())
    }
}
