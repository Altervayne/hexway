//! A seed's row, drawn: the seed as a hexagon and its `#RRGGBB` field, then
//! its three sliders, each with its channel's name and value, and under the
//! accent's a line when part of a track is out of reach, wrapped where the
//! row is narrow. The row keeps its height whether that line shows or not,
//! so nothing moves under the pointer while a thumb is dragged.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::control_size::HEX_FIELD_WIDTH;
use super::super::copy;
use super::super::model::SettingsModel;
use super::super::rows::RowId;
use super::super::target::Target;
use super::Seed;
use super::seed_values::refused_spans;
use crate::config::{AccentSeed, SurfaceSetting};
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::controls::{
    FIELD_HEIGHT, FieldLook, SeedChannel, TrackLook, channel_values, draw_seed_track,
    draw_text_field, track_stops, wrap,
};

/// One slider's line, the gap under the head, and the stop line.
const SLIDER_LINE: f32 = 28.0;
const HEAD_GAP: f32 = 8.0;
/// The stop line's padding and each of its lines.
const STOP_PADDING: f32 = 2.0;
const STOP_LINE: f32 = 16.0;
/// The channel's name before a track, and its value after.
const NAME_WIDTH: f32 = 88.0;
const VALUE_WIDTH: f32 = 48.0;
/// How many samples each track's gradient is drawn from: the hue's turns
/// through every colour, so it takes more.
const HUE_STOPS: usize = 7;
const OTHER_STOPS: usize = 5;

/// The stop line's words in `catalog`, wrapped past the channel names in a
/// row `room` wide.
fn stop_lines(room: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> Vec<String> {
    let caption = |text: &str| measure(text, TextStyle::Caption);
    wrap(&caption, catalog.text(copy::SEED_STOPPED), (room - NAME_WIDTH).max(80.0))
}

/// A seed row's whole height in a row `room` wide.
pub(super) fn seed_height(room: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> f32 {
    let stop = stop_lines(room, measure, catalog).len() as f32 * STOP_LINE + STOP_PADDING * 2.0;
    FIELD_HEIGHT + HEAD_GAP + SLIDER_LINE * 3.0 + stop
}

/// What a seed's field holds at rest: the value the file sets, or nothing
/// when it sets none of its own.
pub(in crate::ui) fn seed_text(model: &SettingsModel, seed: Seed) -> String {
    let look = &model.settings.look;
    match seed {
        Seed::Accent => match look.accent {
            custom @ AccentSeed::Custom { .. } => custom.canonical_text(),
            AccentSeed::Curated(_) => String::new(),
        },
        Seed::Surfaces => match look.surfaces {
            SurfaceSetting::Custom(colour) => colour.canonical_text(),
            SurfaceSetting::Family(_) => String::new(),
        },
        Seed::Text => look.text.map(|text| text.canonical_text()).unwrap_or_default(),
    }
}

fn channel_name(channel: SeedChannel) -> TextKey {
    match channel {
        SeedChannel::Hue => copy::CHANNEL_HUE,
        SeedChannel::Saturation => copy::CHANNEL_SATURATION,
        SeedChannel::Chroma => copy::CHANNEL_CHROMA,
        SeedChannel::Lightness => copy::CHANNEL_LIGHTNESS,
    }
}

/// A channel's value as its line shows it: a hue in degrees, the others in
/// whole percent.
fn value_text(channel: SeedChannel, value: f32) -> String {
    match channel {
        SeedChannel::Hue => format!("{}", value.round() as i32),
        _ => format!("{}", (value * 100.0).round() as i32),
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
        let id = RowId::Seed(seed);
        let shown = seed.shown(palette);
        self.colours.shown.retain(|(kept, _)| *kept != seed);
        self.colours.shown.push((seed, shown));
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
        context.fill_shape(&swatch, Fill::Solid(shown.to_color()))?;
        context.outline_shape(&swatch, palette.stroke_strong)?;
        let field = LogicalRect {
            left: bounds.left + 40.0,
            top: bounds.top,
            right: bounds.left + 40.0 + HEX_FIELD_WIDTH,
            bottom: bounds.top + FIELD_HEIGHT,
        };
        let editing = self
            .field
            .as_ref()
            .filter(|field| field.row == Some(id))
            .map(|field| &field.edit);
        let text = self.typed_text(id).map_or_else(|| seed_text(&self.model, seed), str::to_owned);
        let look = FieldLook {
            text: &text,
            placeholder: "#RRGGBB",
            editing,
            refused: self.note.as_ref().is_some_and(|(row, _)| *row == id),
            disabled,
            lead: 0.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = draw_text_field(context, palette, self.style, field, &look)?;
        if editing.is_some() {
            self.caret = caret;
        }
        self.field_hit(context, palette, field, id, disabled)?;
        let channels = seed.channels();
        let values = match self.colours.drag {
            Some(drag) if drag.seed == seed => drag.values,
            _ => channel_values(shown, &channels),
        };
        let mut stopped = false;
        for (index, range) in channels.iter().enumerate() {
            let top = field.bottom + HEAD_GAP + index as f32 * SLIDER_LINE;
            let line = LogicalRect {
                top,
                bottom: top + SLIDER_LINE,
                ..bounds
            };
            let name = LogicalRect {
                right: line.left + NAME_WIDTH,
                ..line
            };
            context.draw_text(
                self.catalog.text(channel_name(range.channel)),
                TextStyle::Caption,
                name,
                palette.text_secondary,
                TextAlignment::Leading,
            )?;
            let value = LogicalRect {
                left: line.right - VALUE_WIDTH,
                ..line
            };
            context.draw_text(
                &value_text(range.channel, values[index]),
                TextStyle::BarValue,
                value,
                palette.text_primary,
                TextAlignment::Trailing,
            )?;
            let track = LogicalRect {
                left: name.right,
                right: value.left - 12.0,
                ..line
            };
            let count = if range.channel == SeedChannel::Hue {
                HUE_STOPS
            } else {
                OTHER_STOPS
            };
            let stops = track_stops(values, &channels, index, count);
            let refused = refused_spans((seed, palette), values, index);
            stopped |= !refused.is_empty();
            let look = TrackLook {
                stops: &stops,
                refused: &refused,
                fraction: range.fraction_of(values[index]),
                style: self.style,
            };
            draw_seed_track(context, palette, track, &look)?;
            if !disabled {
                self.hits.push((track, Target::SeedTrack(seed, index)));
            }
        }
        if stopped {
            let measure = |text: &str, style| context.measure_text(text, style).width;
            let lines = stop_lines(bounds.width(), &measure, self.catalog);
            let top = field.bottom + HEAD_GAP + SLIDER_LINE * 3.0 + STOP_PADDING;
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
