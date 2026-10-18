//! The glyphs of the quick settings panel's rows that open Windows' own
//! pages, on the set's 20-unit canvas: energy saver (the battery's body with
//! a leaf), Do not disturb (a ring, a hexagon on console, crossed by a bar),
//! and Night light (a sun setting on its horizon). Power mode is the shipped
//! pulse; Airplane mode and Bluetooth are the network glyphs'.

// -- Crate Imports --
use crate::render::{Glyph, GlyphStep};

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

pub(in crate::ui) const ENERGY_SAVER: Glyph = glyph(&[
    Move(3.5, 5.5),
    Line(14.5, 5.5),
    arc(16.0, 7.0, 1.5),
    Line(16.0, 13.0),
    arc(14.5, 14.5, 1.5),
    Line(3.5, 14.5),
    arc(2.0, 13.0, 1.5),
    Line(2.0, 7.0),
    arc(3.5, 5.5, 1.5),
    Close,
    Move(6.0, 12.5),
    arc(12.0, 7.5, 4.0),
    arc(6.0, 12.5, 4.0),
    Close,
]);

pub(in crate::ui) const DO_NOT_DISTURB: Glyph = glyph(&[
    Move(3.0, 10.0),
    arc(17.0, 10.0, 7.0),
    arc(3.0, 10.0, 7.0),
    Close,
    Move(6.5, 10.0),
    Line(13.5, 10.0),
]);
pub(in crate::ui) const CONSOLE_DO_NOT_DISTURB: Glyph = glyph(&[
    Move(6.5, 4.0),
    Line(13.5, 4.0),
    Line(17.0, 10.0),
    Line(13.5, 16.0),
    Line(6.5, 16.0),
    Line(3.0, 10.0),
    Close,
    Move(6.5, 10.0),
    Line(13.5, 10.0),
]);

pub(in crate::ui) const NIGHT_LIGHT: Glyph = glyph(&[
    Move(3.0, 14.0),
    Line(17.0, 14.0),
    Move(5.0, 14.0),
    arc(15.0, 14.0, 5.0),
    Move(10.0, 5.5),
    Line(10.0, 7.0),
    Move(4.5, 8.5),
    Line(5.5, 9.5),
    Move(15.5, 8.5),
    Line(14.5, 9.5),
]);

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CONSOLE_DO_NOT_DISTURB, DO_NOT_DISTURB, ENERGY_SAVER, NIGHT_LIGHT};
    use crate::render::GlyphStep;

    #[test]
    fn every_point_sits_on_the_canvas() {
        for glyph in [ENERGY_SAVER, DO_NOT_DISTURB, CONSOLE_DO_NOT_DISTURB, NIGHT_LIGHT] {
            for step in glyph.steps {
                if let GlyphStep::Move(x, y) | GlyphStep::Line(x, y) | GlyphStep::Arc { x, y, .. } = *step {
                    assert!((1.0..=19.0).contains(&x) && (1.0..=19.0).contains(&y), "({x}, {y})");
                }
            }
        }
    }
}
