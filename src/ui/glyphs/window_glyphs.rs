//! The glyphs of a window's own menu: the window as it stands, minimized to
//! a line, filling its screen, at either half of it, and on another screen.

// -- Crate Imports --
use crate::render::{Glyph, GlyphStep};

use GlyphStep::{Close, Line, Move};

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph { canvas: 20.0, steps, parts: &[] }
}

/// A window with its title bar: back to its own size.
pub(in crate::ui) const RESTORE: Glyph = glyph(&[
    Move(3.0, 4.5),
    Line(17.0, 4.5),
    Line(17.0, 15.5),
    Line(3.0, 15.5),
    Close,
    Move(3.0, 7.5),
    Line(17.0, 7.5),
]);

pub(in crate::ui) const MINIMIZE: Glyph = glyph(&[Move(4.5, 10.0), Line(15.5, 10.0)]);

pub(in crate::ui) const MAXIMIZE: Glyph = glyph(&[Move(4.5, 4.5), Line(15.5, 4.5), Line(15.5, 15.5), Line(4.5, 15.5), Close]);

/// A screen, its left half hatched.
pub(in crate::ui) const SNAP_LEFT: Glyph = glyph(&[
    Move(3.0, 4.5),
    Line(17.0, 4.5),
    Line(17.0, 15.5),
    Line(3.0, 15.5),
    Close,
    Move(10.0, 4.5),
    Line(10.0, 15.5),
    Move(4.5, 7.0),
    Line(4.5, 13.0),
    Move(6.25, 7.0),
    Line(6.25, 13.0),
    Move(8.0, 7.0),
    Line(8.0, 13.0),
]);

/// A screen, its right half hatched.
pub(in crate::ui) const SNAP_RIGHT: Glyph = glyph(&[
    Move(3.0, 4.5),
    Line(17.0, 4.5),
    Line(17.0, 15.5),
    Line(3.0, 15.5),
    Close,
    Move(10.0, 4.5),
    Line(10.0, 15.5),
    Move(12.0, 7.0),
    Line(12.0, 13.0),
    Move(13.75, 7.0),
    Line(13.75, 13.0),
    Move(15.5, 7.0),
    Line(15.5, 13.0),
]);

/// A screen and the edge of another behind it.
pub(in crate::ui) const OTHER_SCREEN: Glyph = glyph(&[
    Move(2.5, 4.0),
    Line(12.5, 4.0),
    Line(12.5, 11.5),
    Line(2.5, 11.5),
    Close,
    Move(15.0, 8.0),
    Line(17.5, 8.0),
    Line(17.5, 16.0),
    Line(9.0, 16.0),
    Line(9.0, 13.5),
    Move(5.0, 15.0),
    Line(7.0, 15.0),
]);

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MAXIMIZE, MINIMIZE, OTHER_SCREEN, RESTORE, SNAP_LEFT, SNAP_RIGHT};
    use crate::render::GlyphStep;

    #[test]
    fn every_point_sits_on_the_canvas() {
        for glyph in [RESTORE, MINIMIZE, MAXIMIZE, SNAP_LEFT, SNAP_RIGHT, OTHER_SCREEN] {
            assert_eq!(glyph.canvas, 20.0);
            for step in glyph.steps {
                if let GlyphStep::Move(x, y) | GlyphStep::Line(x, y) = *step {
                    assert!((1.0..=19.0).contains(&x) && (1.0..=19.0).contains(&y), "({x}, {y})");
                }
            }
        }
    }
}
