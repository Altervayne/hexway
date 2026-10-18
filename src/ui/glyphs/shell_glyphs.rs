//! The shell's glyphs, on the set's 20-unit canvas: the Notifications
//! element's bell and the slash Quiet mode and Focus cross it with, and
//! Hexway's indicators for the microphone, the camera and the location in
//! use; and the warning and error marks on a balloon's banner. The microphone's capsule squares off on console, as the set's
//! rounded corners do; the location pin's dot is filled.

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

pub(in crate::ui) const BELL: Glyph = glyph(&[
    Move(5.0, 14.0),
    Line(5.0, 9.2),
    arc(15.0, 9.2, 5.0),
    Line(15.0, 14.0),
    Line(16.5, 15.5),
    Line(3.5, 15.5),
    Line(5.0, 14.0),
    Close,
    Move(8.5, 17.5),
    Line(11.5, 17.5),
]);

/// The slash across the bell while Quiet mode or Focus is on.
pub(in crate::ui) const BELL_SLASH: Glyph = glyph(&[Move(3.0, 3.0), Line(17.0, 17.0)]);

/// A balloon's warning: a triangle with its stroke and point.
pub(in crate::ui) const BALLOON_WARNING: Glyph = glyph(&[
    Move(10.0, 3.0),
    Line(18.0, 17.0),
    Line(2.0, 17.0),
    Close,
    Move(10.0, 8.0),
    Line(10.0, 12.0),
    Move(10.0, 14.5),
    Line(10.0, 15.0),
]);

/// A balloon's error: a circle with its stroke and point.
pub(in crate::ui) const BALLOON_ERROR: Glyph = glyph(&[
    Move(3.0, 10.0),
    arc(17.0, 10.0, 7.0),
    arc(3.0, 10.0, 7.0),
    Close,
    Move(10.0, 6.0),
    Line(10.0, 11.0),
    Move(10.0, 13.5),
    Line(10.0, 14.0),
]);

/// The microphone's stand under either capsule.
const MICROPHONE_STAND: [GlyphStep; 4] = [
    Move(4.0, 9.5),
    Arc {
        x: 16.0,
        y: 9.5,
        radius: 6.0,
        clockwise: false,
        large: false,
    },
    Move(10.0, 15.5),
    Line(10.0, 17.5),
];

pub(in crate::ui) const MICROPHONE: Glyph = glyph(&[
    Move(7.0, 5.5),
    arc(13.0, 5.5, 3.0),
    Line(13.0, 9.5),
    arc(7.0, 9.5, 3.0),
    Close,
    MICROPHONE_STAND[0],
    MICROPHONE_STAND[1],
    MICROPHONE_STAND[2],
    MICROPHONE_STAND[3],
]);

pub(in crate::ui) const CONSOLE_MICROPHONE: Glyph = glyph(&[
    Move(7.0, 2.5),
    Line(13.0, 2.5),
    Line(13.0, 12.5),
    Line(7.0, 12.5),
    Close,
    MICROPHONE_STAND[0],
    MICROPHONE_STAND[1],
    MICROPHONE_STAND[2],
    MICROPHONE_STAND[3],
]);

pub(in crate::ui) const CAMERA: Glyph = glyph(&[
    Move(4.0, 5.5),
    Line(12.0, 5.5),
    arc(13.5, 7.0, 1.5),
    Line(13.5, 13.0),
    arc(12.0, 14.5, 1.5),
    Line(4.0, 14.5),
    arc(2.5, 13.0, 1.5),
    Line(2.5, 7.0),
    arc(4.0, 5.5, 1.5),
    Close,
    Move(13.5, 8.5),
    Line(17.5, 6.5),
    Line(17.5, 13.5),
    Line(13.5, 11.5),
]);

pub(in crate::ui) const LOCATION: Glyph = glyph(&[
    Move(10.0, 17.5),
    Line(6.2, 12.9),
    Line(4.9, 10.2),
    Line(4.5, 8.0),
    arc(15.5, 8.0, 5.5),
    Line(15.1, 10.2),
    Line(13.8, 12.9),
    Close,
]);

/// The pin's dot, filled.
pub(in crate::ui) const LOCATION_DOT: Glyph = glyph(&[Move(8.4, 8.0), arc(11.6, 8.0, 1.6), arc(8.4, 8.0, 1.6), Close]);

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BELL, BELL_SLASH, CAMERA, CONSOLE_MICROPHONE, LOCATION, LOCATION_DOT, MICROPHONE};
    use crate::render::GlyphStep;

    #[test]
    fn every_point_sits_on_the_canvas() {
        for glyph in [BELL, BELL_SLASH, MICROPHONE, CONSOLE_MICROPHONE, CAMERA, LOCATION, LOCATION_DOT] {
            assert_eq!(glyph.canvas, 20.0);
            for step in glyph.steps {
                if let GlyphStep::Move(x, y) | GlyphStep::Line(x, y) | GlyphStep::Arc { x, y, .. } = *step {
                    assert!((1.0..=19.0).contains(&x) && (1.0..=19.0).contains(&y), "({x}, {y})");
                }
            }
        }
    }
}
