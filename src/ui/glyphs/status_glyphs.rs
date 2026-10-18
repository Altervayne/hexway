//! The sound and media glyphs, on the set's 20-unit canvas: the speaker
//! body and its three waves (arcs on premium, chevrons on console), the mute
//! cross, the output devices, and the transport buttons, which are filled as
//! every player draws them. The volume is drawn in parts so the waves it
//! does not reach take the unlit colour; a glyph never animates, a new state
//! swaps the drawing.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError, Glyph, GlyphFinish, GlyphStep, LogicalRect, RenderContext};
use crate::ui::status::VolumeShown;

use GlyphStep::{Arc, Close, Line, Move};

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph {
        canvas: 20.0,
        steps,
        parts: &[],
    }
}

/// A clockwise arc of radius `r` to `(x, y)`.
const fn arc(x: f32, y: f32, r: f32) -> GlyphStep {
    Arc {
        x,
        y,
        radius: r,
        clockwise: true,
        large: false,
    }
}

const VOLUME_BODY: Glyph = glyph(&[
    Move(3.0, 7.5),
    Line(6.0, 7.5),
    Line(10.0, 4.0),
    Line(10.0, 16.0),
    Line(6.0, 12.5),
    Line(3.0, 12.5),
    Close,
]);

/// The waves about (10, 10), radii 3, 5.5 and 8, from -45 to +45 degrees.
const WAVES: [Glyph; 3] = [
    glyph(&[Move(12.121, 7.879), arc(12.121, 12.121, 3.0)]),
    glyph(&[Move(13.889, 6.111), arc(13.889, 13.889, 5.5)]),
    glyph(&[Move(15.657, 4.343), arc(15.657, 15.657, 8.0)]),
];

/// The console's waves: chevrons through the same points.
const CONSOLE_WAVES: [Glyph; 3] = [
    glyph(&[Move(11.8, 7.75), Line(13.0, 10.0), Line(11.8, 12.25)]),
    glyph(&[Move(13.3, 5.875), Line(15.5, 10.0), Line(13.3, 14.125)]),
    glyph(&[Move(14.8, 4.0), Line(18.0, 10.0), Line(14.8, 16.0)]),
];

pub(in crate::ui) const MUTE_CROSS: Glyph = glyph(&[Move(13.0, 7.5), Line(18.0, 12.5), Move(18.0, 7.5), Line(13.0, 12.5)]);

pub(in crate::ui) const SPEAKER: Glyph = glyph(&[
    Move(6.5, 2.5),
    Line(13.5, 2.5),
    arc(15.0, 4.0, 1.5),
    Line(15.0, 16.0),
    arc(13.5, 17.5, 1.5),
    Line(6.5, 17.5),
    arc(5.0, 16.0, 1.5),
    Line(5.0, 4.0),
    arc(6.5, 2.5, 1.5),
    Close,
    Move(7.0, 12.0),
    arc(13.0, 12.0, 3.0),
    arc(7.0, 12.0, 3.0),
    Close,
    Move(9.2, 6.0),
    arc(10.8, 6.0, 0.8),
    arc(9.2, 6.0, 0.8),
    Close,
]);

pub(in crate::ui) const HEADSET: Glyph = glyph(&[
    Move(4.0, 13.0),
    Line(4.0, 10.0),
    arc(16.0, 10.0, 6.0),
    Line(16.0, 13.0),
    Move(3.0, 12.0),
    Line(6.5, 12.0),
    Line(6.5, 17.0),
    Line(3.0, 17.0),
    Close,
    Move(13.5, 12.0),
    Line(17.0, 12.0),
    Line(17.0, 17.0),
    Line(13.5, 17.0),
    Close,
]);

pub(in crate::ui) const PLAY: Glyph = glyph(&[Move(6.5, 4.0), Line(16.0, 10.0), Line(6.5, 16.0), Close]);

pub(in crate::ui) const PAUSE: Glyph = glyph(&[
    Move(5.5, 4.5),
    Line(8.5, 4.5),
    Line(8.5, 15.5),
    Line(5.5, 15.5),
    Close,
    Move(11.5, 4.5),
    Line(14.5, 4.5),
    Line(14.5, 15.5),
    Line(11.5, 15.5),
    Close,
]);

pub(in crate::ui) const PREVIOUS: Glyph = glyph(&[
    Move(16.0, 4.5),
    Line(8.0, 10.0),
    Line(16.0, 15.5),
    Close,
    Move(4.0, 4.5),
    Line(6.2, 4.5),
    Line(6.2, 15.5),
    Line(4.0, 15.5),
    Close,
]);

pub(in crate::ui) const NEXT: Glyph = glyph(&[
    Move(4.0, 4.5),
    Line(12.0, 10.0),
    Line(4.0, 15.5),
    Close,
    Move(13.8, 4.5),
    Line(16.0, 4.5),
    Line(16.0, 15.5),
    Line(13.8, 15.5),
    Close,
]);

/// Draw the volume glyph in `bounds`: the body in `colour`, the waves it
/// reaches lit and the rest unlit; muted, the cross in place of the waves;
/// no output, the body unlit under the cross.
pub(in crate::ui) fn draw_volume(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    shown: VolumeShown,
    colour: Color,
    palette: &Palette,
    finish: GlyphFinish,
) -> Result<(), RenderError> {
    let unlit = palette.text_disabled;
    let (body, crossed) = match shown {
        VolumeShown::NoOutput => (unlit, true),
        VolumeShown::Level { muted: true, .. } => (colour, true),
        VolumeShown::Level { .. } => (colour, false),
        VolumeShown::Unknown => (unlit, false),
    };
    context.stroke_glyph(&VOLUME_BODY, bounds, body, finish)?;
    if crossed {
        return context.stroke_glyph(&MUTE_CROSS, bounds, colour, finish);
    }
    let waves = match finish {
        GlyphFinish::Round => &WAVES,
        GlyphFinish::Square => &CONSOLE_WAVES,
    };
    for (index, wave) in waves.iter().enumerate() {
        let lit = index < usize::from(shown.waves());
        context.stroke_glyph(wave, bounds, if lit { colour } else { unlit }, finish)?;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CONSOLE_WAVES, HEADSET, MUTE_CROSS, NEXT, PAUSE, PLAY, PREVIOUS, SPEAKER, VOLUME_BODY, WAVES};
    use crate::render::{Glyph, GlyphStep};

    fn points(glyph: &Glyph) -> Vec<(f32, f32)> {
        glyph
            .steps
            .iter()
            .filter_map(|step| match *step {
                GlyphStep::Move(x, y) | GlyphStep::Line(x, y) => Some((x, y)),
                GlyphStep::Arc { x, y, .. } => Some((x, y)),
                GlyphStep::Close => None,
            })
            .collect()
    }

    #[test]
    fn every_point_sits_on_the_canvas() {
        let mut glyphs = vec![VOLUME_BODY, MUTE_CROSS, SPEAKER, HEADSET, PLAY, PAUSE, PREVIOUS, NEXT];
        glyphs.extend(WAVES);
        glyphs.extend(CONSOLE_WAVES);
        for glyph in glyphs {
            for (x, y) in points(&glyph) {
                assert!((1.0..=19.0).contains(&x) && (1.0..=19.0).contains(&y), "({x}, {y})");
            }
        }
    }

    #[test]
    fn the_waves_and_the_cross_stay_clear_of_the_body() {
        let body_right = points(&VOLUME_BODY).into_iter().map(|(x, _)| x).fold(0.0, f32::max);
        for wave in WAVES.iter().chain(&CONSOLE_WAVES).chain([&MUTE_CROSS]) {
            assert!(points(wave).iter().all(|(x, _)| *x > body_right + 1.0));
        }
    }
}
