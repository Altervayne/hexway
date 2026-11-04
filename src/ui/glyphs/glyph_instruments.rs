//! The screen tools' glyphs: the ruler, its edge snap and its box, and the
//! colour picker's dropper, on the same 20-unit canvas as Start's other
//! glyphs.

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

/// A dropper: its tube from the tip up to the bulb, and the squeeze cap.
pub(in crate::ui) const EYEDROPPER: Glyph = glyph(&[
    Move(3.5, 16.5),
    Line(4.0, 14.0),
    Line(10.5, 7.5),
    Line(12.5, 9.5),
    Line(6.0, 16.0),
    Close,
    Move(9.5, 6.5),
    Line(13.5, 10.5),
    Move(12.5, 7.5),
    Line(14.0, 3.5),
    Line(17.0, 3.5),
    Line(18.0, 5.5),
    Line(16.5, 8.5),
    Line(12.5, 7.5),
]);

/// Two arrows the other way round, one above the other: a swap.
pub(in crate::ui) const SWAP: Glyph = glyph(&[
    Move(3.0, 7.0),
    Line(17.0, 7.0),
    Move(13.0, 3.5),
    Line(17.0, 7.0),
    Line(13.0, 10.5),
    Move(17.0, 13.0),
    Line(3.0, 13.0),
    Move(7.0, 9.5),
    Line(3.0, 13.0),
    Line(7.0, 16.5),
]);

/// A rectangle measured whole.
pub(in crate::ui) const BOX: Glyph = glyph(&[Move(3.0, 5.0), Line(17.0, 5.0), Line(17.0, 15.0), Line(3.0, 15.0), Close]);
