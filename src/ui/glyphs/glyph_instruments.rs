//! The screen tools' glyphs: the ruler, its edge snap and its box, on the
//! same 20-unit canvas as Start's other glyphs.

// -- Crate Imports --
use crate::render::{Glyph, GlyphStep};

use GlyphStep::{Close, Line, Move};

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph {
        canvas: 20.0,
        steps,
        parts: &[],
    }
}

/// A measured line between two end caps, three ticks on it.
pub(in crate::ui) const RULER: Glyph = glyph(&[
    Move(2.5, 11.0),
    Line(17.5, 11.0),
    Move(2.5, 7.5),
    Line(2.5, 14.5),
    Move(17.5, 7.5),
    Line(17.5, 14.5),
    Move(6.25, 11.0),
    Line(6.25, 8.5),
    Move(10.0, 11.0),
    Line(10.0, 8.5),
    Move(13.75, 11.0),
    Line(13.75, 8.5),
]);

/// An edge, and a mark pulled in against it.
pub(in crate::ui) const SNAP: Glyph = glyph(&[
    Move(4.0, 3.0),
    Line(4.0, 17.0),
    Move(8.0, 10.0),
    Line(16.0, 10.0),
    Move(8.0, 10.0),
    Line(11.0, 7.0),
    Move(8.0, 10.0),
    Line(11.0, 13.0),
]);

/// A rectangle measured whole.
pub(in crate::ui) const BOX: Glyph = glyph(&[Move(3.0, 5.0), Line(17.0, 5.0), Line(17.0, 15.0), Line(3.0, 15.0), Close]);
