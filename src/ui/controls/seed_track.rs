//! A colour seed's slider: one channel of the colour (hue, saturation,
//! chroma or lightness) across its range, drawn as the colour itself changing
//! along the track. The gradient is one two-stop rectangle per pair of
//! neighbouring samples, their edges on whole device pixels so they abut,
//! with a solid round cap at each end; a span the colour may not take is laid
//! over the track, and the thumb is a ring that reads on any colour. The
//! maths is pure, so the thumb's place and the value under the pointer are
//! tested without a renderer.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::{Hsl, Palette, Rgb8};
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis};

/// The track's height, the thumb's side, and the solid cap at each end.
pub(in crate::ui) const TRACK_HEIGHT: f32 = 8.0;
const THUMB_SIDE: f32 = 16.0;
const CAP: f32 = 4.0;

/// Which part of a colour a slider moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum SeedChannel {
    Hue,
    Saturation,
    /// How colourful, in absolute terms: saturation times the room the
    /// lightness leaves.
    Chroma,
    Lightness,
}

/// A channel and the part of it a seed may take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct ChannelRange {
    pub(in crate::ui) channel: SeedChannel,
    pub(in crate::ui) low: f32,
    pub(in crate::ui) high: f32,
}

impl ChannelRange {
    /// Where `value` sits along the track, from 0 to 1.
    pub(in crate::ui) fn fraction_of(self, value: f32) -> f32 {
        if self.high <= self.low {
            return 0.0;
        }
        ((value - self.low) / (self.high - self.low)).clamp(0.0, 1.0)
    }

    /// The value at `fraction` along the track.
    pub(in crate::ui) fn value_at(self, fraction: f32) -> f32 {
        self.low + (self.high - self.low) * fraction.clamp(0.0, 1.0)
    }
}

/// The room lightness leaves for colour: 0 at black and white, 1 at middle.
fn room(lightness: f32) -> f32 {
    1.0 - (2.0 * lightness - 1.0).abs()
}

/// A colour's three slider values, in the order of `channels`.
pub(in crate::ui) fn channel_values(colour: Rgb8, channels: &[ChannelRange; 3]) -> [f32; 3] {
    let hsl = colour.to_hsl();
    channels.map(|range| match range.channel {
        SeedChannel::Hue => hsl.hue,
        SeedChannel::Saturation => hsl.saturation,
        SeedChannel::Chroma => hsl.saturation * room(hsl.lightness),
        SeedChannel::Lightness => hsl.lightness,
    })
}

/// The colour three slider values make.
pub(in crate::ui) fn colour_of(values: [f32; 3], channels: &[ChannelRange; 3]) -> Rgb8 {
    let mut hsl = Hsl {
        hue: 0.0,
        saturation: 0.0,
        lightness: 0.5,
    };
    let mut chroma = None;
    for (value, range) in values.iter().zip(channels) {
        match range.channel {
            SeedChannel::Hue => hsl.hue = value.rem_euclid(360.0),
            SeedChannel::Saturation => hsl.saturation = value.clamp(0.0, 1.0),
            SeedChannel::Chroma => chroma = Some(value.max(0.0)),
            SeedChannel::Lightness => hsl.lightness = value.clamp(0.0, 1.0),
        }
    }
    if let Some(chroma) = chroma {
        let room = room(hsl.lightness);
        hsl.saturation = if room <= f32::EPSILON {
            0.0
        } else {
            (chroma / room).min(1.0)
        };
    }
    hsl.to_rgb8()
}

/// The colours along channel `index`'s track, the others held at `values`.
pub(in crate::ui) fn track_stops(
    values: [f32; 3],
    channels: &[ChannelRange; 3],
    index: usize,
    count: usize,
) -> Vec<Rgb8> {
    (0..count)
        .map(|stop| {
            let mut at = values;
            at[index] = channels[index].value_at(stop as f32 / (count - 1).max(1) as f32);
            colour_of(at, channels)
        })
        .collect()
}

/// The left edges of each stop's segment along `track`, snapped by
/// `snap`, inside the end caps: one more edge than segments.
pub(in crate::ui) fn segment_edges(track: LogicalRect, segments: usize, snap: &dyn Fn(f32) -> f32) -> Vec<f32> {
    let inner = (track.width() - CAP * 2.0).max(0.0);
    (0..=segments)
        .map(|edge| snap(track.left + CAP + inner * edge as f32 / segments.max(1) as f32))
        .collect()
}

/// The thumb's centre along `track` for `fraction`.
pub(in crate::ui) fn thumb_x(track: LogicalRect, fraction: f32) -> f32 {
    track.left + CAP + (track.width() - CAP * 2.0).max(0.0) * fraction.clamp(0.0, 1.0)
}

/// The fraction along `track` under the pointer at `x`.
pub(in crate::ui) fn fraction_at(track: LogicalRect, x: f32) -> f32 {
    let inner = (track.width() - CAP * 2.0).max(1.0);
    ((x - track.left - CAP) / inner).clamp(0.0, 1.0)
}

/// What a track draws: its stops, the spans out of reach as fractions, and
/// where its thumb is.
pub(in crate::ui) struct TrackLook<'a> {
    pub(in crate::ui) stops: &'a [Rgb8],
    pub(in crate::ui) refused: &'a [(f32, f32)],
    pub(in crate::ui) fraction: f32,
    pub(in crate::ui) style: BarStyle,
}

/// Draw a track filling `track`'s width, centred on its height.
pub(in crate::ui) fn draw_seed_track(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    track: LogicalRect,
    look: &TrackLook<'_>,
) -> Result<(), RenderError> {
    let middle = (track.top + track.bottom) / 2.0;
    let bar = LogicalRect {
        top: middle - TRACK_HEIGHT / 2.0,
        bottom: middle + TRACK_HEIGHT / 2.0,
        ..track
    };
    let (Some(first), Some(last)) = (look.stops.first(), look.stops.last()) else {
        return Ok(());
    };
    let scale = context.dpi_scale();
    let edges = segment_edges(bar, look.stops.len().saturating_sub(1), &|x| scale.snap(x));
    let cap = |left: f32| Shape::RoundedRect {
        bounds: LogicalRect {
            left,
            right: left + CAP * 2.0,
            ..bar
        },
        radius: CAP,
    };
    context.fill_shape(&cap(bar.left), Fill::Solid(first.to_color()))?;
    context.fill_shape(&cap(bar.right - CAP * 2.0), Fill::Solid(last.to_color()))?;
    for (index, pair) in look.stops.windows(2).enumerate() {
        let segment = LogicalRect {
            left: edges[index],
            right: edges[index + 1],
            ..bar
        };
        let fill = Fill::HorizontalGradient {
            left: pair[0].to_color(),
            right: pair[1].to_color(),
        };
        context.fill_shape(&Shape::Rect(segment), fill)?;
    }
    for (from, to) in look.refused {
        let span = LogicalRect {
            left: thumb_x(bar, *from),
            right: thumb_x(bar, *to),
            ..bar
        };
        context.fill_shape(&Shape::Rect(span), Fill::Solid(palette.meter_track))?;
        for x in [span.left, span.right - scale.device_pixel()] {
            let end = LogicalRect {
                left: x,
                right: x + scale.device_pixel(),
                ..bar
            };
            context.fill_rect(end, palette.stroke_strong)?;
        }
    }
    let x = thumb_x(bar, look.fraction);
    let thumb = |grown: f32| match look.style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds: centred(x, middle, THUMB_SIDE + grown * 2.0, THUMB_SIDE + grown * 2.0),
            radius: THUMB_SIDE / 2.0 + grown,
        },
        BarStyle::Console => Shape::Hexagon {
            bounds: centred(x, middle, 10.0 + grown * 2.0, 18.0 + grown * 2.0),
            point_depth: 3.0,
            axis: ShapeAxis::Vertical,
        },
    };
    context.outline_shape(&thumb(1.0), palette.surface_base)?;
    context.stroke_shape(&thumb(0.0), 2.0, palette.text_primary)
}

fn centred(x: f32, y: f32, width: f32, height: f32) -> LogicalRect {
    LogicalRect {
        left: x - width / 2.0,
        top: y - height / 2.0,
        right: x + width / 2.0,
        bottom: y + height / 2.0,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ChannelRange, SeedChannel, channel_values, colour_of, fraction_at, segment_edges, thumb_x,
        track_stops,
    };
    use crate::render::theme::Rgb8;
    use crate::render::{DpiScale, LogicalRect};

    const SURFACES: [ChannelRange; 3] = [
        ChannelRange {
            channel: SeedChannel::Hue,
            low: 0.0,
            high: 360.0,
        },
        ChannelRange {
            channel: SeedChannel::Chroma,
            low: 0.0,
            high: 0.12,
        },
        ChannelRange {
            channel: SeedChannel::Lightness,
            low: 0.0,
            high: 0.12,
        },
    ];

    #[test]
    fn a_colour_comes_back_through_its_values_within_a_step() {
        let warm = Rgb8::new(0x15, 0x12, 0x0E);
        let back = colour_of(channel_values(warm, &SURFACES), &SURFACES);
        let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
        assert!(near(back.red, warm.red) && near(back.green, warm.green) && near(back.blue, warm.blue));
        let stops = track_stops(channel_values(warm, &SURFACES), &SURFACES, 2, 5);
        assert_eq!(stops.len(), 5);
        assert_eq!(stops[0], Rgb8::new(0, 0, 0));
    }

    #[test]
    fn segments_abut_on_device_pixels_at_every_scale() {
        let track = LogicalRect {
            left: 112.3,
            top: 0.0,
            right: 412.7,
            bottom: 8.0,
        };
        for dots in [96, 120, 144, 168, 192] {
            let scale = DpiScale::from_dots_per_inch(dots);
            let edges = segment_edges(track, 6, &|x| scale.snap(x));
            for edge in &edges {
                let pixels = edge / scale.device_pixel();
                assert!((pixels - pixels.round()).abs() < 1e-3, "{dots}: {edge}");
            }
            assert!(edges.windows(2).all(|pair| pair[0] <= pair[1]));
        }
        let x = thumb_x(track, 0.25);
        assert!((fraction_at(track, x) - 0.25).abs() < 1e-4);
        assert_eq!(fraction_at(track, -50.0), 0.0);
        assert_eq!(fraction_at(track, 900.0), 1.0);
    }
}
