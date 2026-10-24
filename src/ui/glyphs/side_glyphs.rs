//! The glyphs of the side panel's editing, on the same 20-unit canvas as the
//! rest: an icon row (three cells on a line), a divider (a rule between two
//! short ones), and Start with its panel on the left or on the right.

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

pub(in crate::ui) const ICON_ROW: Glyph = glyph(&[
    Move(2.5, 8.0),
    Line(5.5, 8.0),
    Line(5.5, 11.0),
    Line(2.5, 11.0),
    Close,
    Move(8.5, 8.0),
    Line(11.5, 8.0),
    Line(11.5, 11.0),
    Line(8.5, 11.0),
    Close,
    Move(14.5, 8.0),
    Line(17.5, 8.0),
    Line(17.5, 11.0),
    Line(14.5, 11.0),
    Close,
]);

pub(in crate::ui) const DIVIDER: Glyph = glyph(&[
    Move(3.0, 10.0),
    Line(17.0, 10.0),
    Move(6.0, 5.5),
    Line(14.0, 5.5),
    Move(6.0, 14.5),
    Line(14.0, 14.5),
]);

pub(in crate::ui) const SIDE_LEFT: Glyph = glyph(&[
    Move(2.5, 4.0),
    Line(17.5, 4.0),
    Line(17.5, 16.0),
    Line(2.5, 16.0),
    Close,
    Move(7.5, 4.0),
    Line(7.5, 16.0),
]);

pub(in crate::ui) const SIDE_RIGHT: Glyph = glyph(&[
    Move(2.5, 4.0),
    Line(17.5, 4.0),
    Line(17.5, 16.0),
    Line(2.5, 16.0),
    Close,
    Move(12.5, 4.0),
    Line(12.5, 16.0),
]);
