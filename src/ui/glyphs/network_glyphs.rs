//! The network and radio glyphs, on the set's 20-unit canvas: Wi-Fi's three
//! arcs and its dot (arcs on premium, chevrons and a square dot on console),
//! the cable's port, the small cross that marks no internet, the airplane
//! and Bluetooth. Wi-Fi draws in parts, so a state with no internet dims its
//! arcs and keeps the dot; with no signal level to read, every arc is lit
//! while the internet is there. A glyph never animates: a new state swaps
//! the drawing.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError, Glyph, GlyphFinish, GlyphStep, LogicalRect, RenderContext};
use crate::ui::status::{LinkShown, NetworkShown};

use GlyphStep::{Arc, Close, Line, Move};

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph { canvas: 20.0, steps, parts: &[] }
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

/// The arcs about (10, 16), radii 4, 7.5 and 11, from -135 to -45 degrees.
const WIFI_ARCS: [Glyph; 3] = [
    glyph(&[Move(7.172, 13.172), arc(12.828, 13.172, 4.0)]),
    glyph(&[Move(4.697, 10.697), arc(15.303, 10.697, 7.5)]),
    glyph(&[Move(2.222, 8.222), arc(17.778, 8.222, 11.0)]),
];

/// The console's arcs: chevrons through the same ends and tops.
const CONSOLE_WIFI_ARCS: [Glyph; 3] = [
    glyph(&[Move(7.2, 13.8), Line(10.0, 12.0), Line(12.8, 13.8)]),
    glyph(&[Move(4.75, 11.875), Line(10.0, 8.5), Line(15.25, 11.875)]),
    glyph(&[Move(2.3, 9.95), Line(10.0, 5.0), Line(17.7, 9.95)]),
];

/// The dot under the arcs: a disc r1.4, a 2.4 square on console. Filled.
const WIFI_DOT: Glyph = glyph(&[Move(8.6, 16.0), arc(11.4, 16.0, 1.4), arc(8.6, 16.0, 1.4), Close]);
const CONSOLE_WIFI_DOT: Glyph =
    glyph(&[Move(8.8, 14.8), Line(11.2, 14.8), Line(11.2, 17.2), Line(8.8, 17.2), Close]);

pub(in crate::ui) const SMALL_CROSS: Glyph =
    glyph(&[Move(13.5, 13.5), Line(17.5, 17.5), Move(17.5, 13.5), Line(13.5, 17.5)]);

pub(in crate::ui) const ETHERNET: Glyph = glyph(&[
    Move(4.0, 5.5),
    Line(16.0, 5.5),
    Line(16.0, 13.5),
    Line(13.0, 13.5),
    Line(13.0, 16.0),
    Line(7.0, 16.0),
    Line(7.0, 13.5),
    Line(4.0, 13.5),
    Close,
]);

pub(in crate::ui) const AIRPLANE: Glyph = glyph(&[
    Move(10.0, 2.5),
    Line(10.0, 17.5),
    Move(2.5, 11.0),
    Line(10.0, 7.5),
    Line(17.5, 11.0),
    Move(6.5, 17.0),
    Line(10.0, 15.0),
    Line(13.5, 17.0),
]);

pub(in crate::ui) const BLUETOOTH: Glyph = glyph(&[
    Move(5.5, 6.5),
    Line(14.0, 14.0),
    Line(10.0, 17.5),
    Line(10.0, 2.5),
    Line(14.0, 6.0),
    Line(5.5, 13.5),
]);

/// Draw Wi-Fi's parts in `bounds`: the arcs, the dot (filled), and the cross
/// when given its colour.
fn draw_wifi(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    (arcs_ink, dot_ink, cross): (Color, Color, Option<Color>),
    finish: GlyphFinish,
) -> Result<(), RenderError> {
    let (arcs, dot) = match finish {
        GlyphFinish::Round => (&WIFI_ARCS, &WIFI_DOT),
        GlyphFinish::Square => (&CONSOLE_WIFI_ARCS, &CONSOLE_WIFI_DOT),
    };
    for arc in arcs {
        context.stroke_glyph(arc, bounds, arcs_ink, finish)?;
    }
    context.fill_glyph(dot, bounds, dot_ink)?;
    match cross {
        Some(ink) => context.stroke_glyph(&SMALL_CROSS, bounds, ink, finish),
        None => Ok(()),
    }
}

/// Draw the network's glyph in `bounds` as `network` shows it: Wi-Fi lit, or
/// with its arcs dimmed and the cross when Windows finds no internet; the
/// cable, with the cross then; Wi-Fi unlit with the cross when nothing is
/// connected, or the airplane when no radio is on either; Wi-Fi unlit while
/// not read yet.
pub(in crate::ui) fn draw_network(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    (network, airplane): (&NetworkShown, bool),
    colour: Color,
    palette: &Palette,
    finish: GlyphFinish,
) -> Result<(), RenderError> {
    let unlit = palette.text_disabled;
    match network {
        NetworkShown::Unknown => draw_wifi(context, bounds, (unlit, unlit, None), finish),
        NetworkShown::NotConnected if airplane => context.stroke_glyph(&AIRPLANE, bounds, colour, finish),
        NetworkShown::NotConnected => draw_wifi(context, bounds, (unlit, unlit, Some(colour)), finish),
        NetworkShown::Connected { link: LinkShown::Wireless, internet: true, .. } => {
            draw_wifi(context, bounds, (colour, colour, None), finish)
        }
        NetworkShown::Connected { link: LinkShown::Wireless, internet: false, .. } => {
            draw_wifi(context, bounds, (palette.text_tertiary, colour, Some(colour)), finish)
        }
        NetworkShown::Connected { link: LinkShown::Wired, internet, .. } => {
            context.stroke_glyph(&ETHERNET, bounds, colour, finish)?;
            if !internet {
                context.stroke_glyph(&SMALL_CROSS, bounds, colour, finish)?;
            }
            Ok(())
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        AIRPLANE, BLUETOOTH, CONSOLE_WIFI_ARCS, CONSOLE_WIFI_DOT, ETHERNET, SMALL_CROSS, WIFI_ARCS, WIFI_DOT,
    };
    use crate::render::{Glyph, GlyphStep};

    fn points(glyph: &Glyph) -> Vec<(f32, f32)> {
        glyph
            .steps
            .iter()
            .filter_map(|step| match *step {
                GlyphStep::Move(x, y) | GlyphStep::Line(x, y) | GlyphStep::Arc { x, y, .. } => Some((x, y)),
                GlyphStep::Close => None,
            })
            .collect()
    }

    #[test]
    fn every_point_sits_on_the_canvas() {
        let mut glyphs = vec![WIFI_DOT, CONSOLE_WIFI_DOT, SMALL_CROSS, ETHERNET, AIRPLANE, BLUETOOTH];
        glyphs.extend(WIFI_ARCS);
        glyphs.extend(CONSOLE_WIFI_ARCS);
        for glyph in glyphs {
            for (x, y) in points(&glyph) {
                assert!((1.0..=19.0).contains(&x) && (1.0..=19.0).contains(&y), "({x}, {y})");
            }
        }
    }

    #[test]
    fn the_arcs_ends_lie_on_their_circles_about_the_dot() {
        for (arc, radius) in WIFI_ARCS.iter().zip([4.0_f32, 7.5, 11.0]) {
            for (x, y) in points(arc) {
                let distance = ((x - 10.0).powi(2) + (y - 16.0).powi(2)).sqrt();
                assert!((distance - radius).abs() < 0.01, "{distance} for {radius}");
            }
        }
    }
}
