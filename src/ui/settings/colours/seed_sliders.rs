//! A seed's three sliders, drawn one under the other: each with its channel's
//! name, its track and its value.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::super::target::Target;
use super::Seed;
use super::seed_values::refused_spans;
use crate::locale::TextKey;
use crate::render::theme::{GlassMaterial, Ground, Palette, Rgb8};
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::{SeedChannel, TrackLook, channel_values, colour_of, draw_seed_track, track_stops};

/// One slider's line, and the three.
const SLIDER_LINE: f32 = 28.0;
pub(super) const SLIDERS_HEIGHT: f32 = SLIDER_LINE * 3.0;
/// The channel's name before a track, and its value after.
pub(super) const NAME_WIDTH: f32 = 88.0;
const VALUE_WIDTH: f32 = 48.0;
/// How many samples each track's gradient is drawn from: the hue's turns
/// through every colour, so it takes more.
const HUE_STOPS: usize = 7;
const OTHER_STOPS: usize = 5;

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

/// The spans one track refuses on glass, with what they were measured for:
/// the glass, and the two other channels.
pub(in crate::ui) type KeptSpans = ((GlassMaterial, Ground, [f32; 3]), Vec<(f32, f32)>);

impl SettingsView {
    /// The spans channel `index`'s track refuses. Glass measures each accent on
    /// two surfaces over anything, too slow for every frame, so those are kept
    /// until the glass or another channel changes.
    pub(in crate::ui) fn refused_on(&mut self, (seed, palette): (Seed, &Palette), values: [f32; 3], index: usize) -> Vec<(f32, f32)> {
        let colours = &self.model.colours;
        let Some(glass) = colours.glass.filter(|_| seed == Seed::Accent) else {
            return refused_spans((seed, colours, palette), values, index);
        };
        let mut others = values;
        others[index] = 0.0;
        let measured_for = (glass.material, glass.live, others);
        if let Some((kept, spans)) = &self.colours.refused[index]
            && *kept == measured_for
        {
            return spans.clone();
        }
        let spans = refused_spans((seed, colours, palette), values, index);
        self.colours.refused[index] = Some((measured_for, spans.clone()));
        spans
    }

    /// `seed`'s slider values now, the held slider's among them, and the
    /// colour they stand for. A press on a track starts from these.
    pub(super) fn seed_values(&mut self, seed: Seed) -> ([f32; 3], Rgb8) {
        let shown = seed.shown(&self.model);
        self.colours.shown.retain(|(kept, _)| *kept != seed);
        self.colours.shown.push((seed, shown));
        let channels = seed.channels();
        match self.colours.drag {
            Some(drag) if drag.seed == seed => (drag.values, colour_of(drag.values, &channels)),
            _ => (channel_values(shown, &channels), shown),
        }
    }

    /// Draw `seed`'s sliders at `values` from the top of `area`, across it;
    /// returns whether part of a track is out of reach.
    pub(super) fn draw_seed_sliders(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (seed, values): (Seed, [f32; 3]),
        area: LogicalRect,
        disabled: bool,
    ) -> Result<bool, RenderError> {
        let channels = seed.channels();
        let ink = |live| if disabled { palette.text_disabled } else { live };
        let mut stopped = false;
        for (index, range) in channels.iter().enumerate() {
            let top = area.top + index as f32 * SLIDER_LINE;
            let line = LogicalRect { top, bottom: top + SLIDER_LINE, ..area };
            let name = LogicalRect { right: line.left + NAME_WIDTH, ..line };
            let words = self.catalog.text(channel_name(range.channel));
            context.draw_text(words, TextStyle::Caption, name, ink(palette.text_secondary), TextAlignment::Leading)?;
            let value = LogicalRect { left: line.right - VALUE_WIDTH, ..line };
            let figure = value_text(range.channel, values[index]);
            context.draw_text(&figure, TextStyle::BarValue, value, ink(palette.text_primary), TextAlignment::Trailing)?;
            let track = LogicalRect { left: name.right, right: value.left - 12.0, ..line };
            let count = if range.channel == SeedChannel::Hue { HUE_STOPS } else { OTHER_STOPS };
            let stops = track_stops(values, &channels, index, count);
            let refused = self.refused_on((seed, palette), values, index);
            stopped |= !refused.is_empty();
            let look = TrackLook {
                stops: &stops,
                refused: &refused,
                fraction: range.fraction_of(values[index]),
                style: self.style,
            };
            draw_seed_track(context, palette, track, &look)?;
            if disabled {
                context.fill_shape(&Shape::Rect(track), Fill::Solid(palette.surface_raised.with_alpha(0.6)))?;
            } else {
                self.hits.push((track, Target::SeedTrack(seed, index)));
            }
        }
        Ok(stopped)
    }

    /// Draw `seed`'s `#RRGGBB` field in `field`, over which its row records
    /// where it answers.
    pub(super) fn draw_seed_field(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (seed, field): (Seed, LogicalRect),
        disabled: bool,
    ) -> Result<(), RenderError> {
        let id = super::super::rows::RowId::Seed(seed);
        let editing = self.field.as_ref().filter(|field| field.row == Some(id)).map(|field| &field.edit);
        let text = self.typed_text(id).map_or_else(|| super::seed_draw::seed_text(&self.model, seed), str::to_owned);
        let look = crate::ui::controls::FieldLook {
            text: &text,
            placeholder: "#RRGGBB",
            editing,
            refused: self.note.as_ref().is_some_and(|(row, _)| *row == id),
            disabled,
            lead: 0.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = crate::ui::controls::draw_text_field(context, palette, self.style, field, &look)?;
        if editing.is_some() {
            self.caret = caret;
        }
        self.field_hit(context, palette, field, id, disabled)
    }
}
