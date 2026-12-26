//! The glyphs of the clipboard history: a clip holding a hexagon, a link, a
//! palette, an eye, open or covered, a shield and text without its formatting, on the same
//! 20-unit canvas as the other tool glyphs.

// -- Crate Imports --
use crate::render::{Glyph, GlyphStep};

use GlyphStep::{Arc, Close, Line, Move};

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph { canvas: 20.0, steps, parts: &[] }
}

/// An arc of radius `radius` to `(x, y)`, the short way round.
const fn arc(x: f32, y: f32, radius: f32, clockwise: bool) -> GlyphStep {
    Arc { x, y, radius, clockwise, large: false }
}

/// A clipboard with a hexagon on it.
pub(in crate::ui) const HEX_CLIP: Glyph = glyph(&[
    Move(7.5, 4.0),
    Line(4.5, 4.0),
    Line(4.5, 17.5),
    Line(15.5, 17.5),
    Line(15.5, 4.0),
    Line(12.5, 4.0),
    Move(7.5, 2.5),
    Line(12.5, 2.5),
    Line(12.5, 5.5),
    Line(7.5, 5.5),
    Close,
    Move(8.2, 8.5),
    Line(11.8, 8.5),
    Line(13.6, 11.5),
    Line(11.8, 14.5),
    Line(8.2, 14.5),
    Line(6.4, 11.5),
    Close,
]);

/// Two links of a chain.
pub(in crate::ui) const LINK: Glyph = glyph(&[
    Move(8.0, 12.0),
    Line(12.0, 8.0),
    Move(9.0, 6.0),
    Line(11.0, 4.0),
    arc(16.0, 9.0, 3.54, true),
    Line(14.0, 11.0),
    Move(11.0, 14.0),
    Line(9.0, 16.0),
    arc(4.0, 11.0, 3.54, true),
    Line(6.0, 9.0),
]);

/// A painter's palette.
pub(in crate::ui) const PALETTE: Glyph = glyph(&[
    Move(10.0, 3.0),
    arc(10.0, 17.0, 7.0, false),
    arc(11.1, 14.5, 1.5, false),
    arc(12.1, 12.0, 1.5, true),
    Line(14.0, 12.0),
    arc(17.0, 9.0, 3.0, false),
    arc(10.0, 3.0, 7.0, false),
    Close,
]);

/// An open eye.
pub(in crate::ui) const EYE: Glyph = glyph(&[
    Move(2.0, 10.0),
    arc(18.0, 10.0, 8.9, true),
    arc(2.0, 10.0, 8.9, true),
    Close,
    Move(10.0, 8.0),
    arc(10.0, 12.0, 2.0, true),
    arc(10.0, 8.0, 2.0, true),
    Close,
]);

/// A shield.
pub(in crate::ui) const SHIELD: Glyph = glyph(&[
    Move(10.0, 2.5),
    Line(16.0, 5.0),
    Line(16.0, 10.0),
    arc(10.0, 17.5, 9.0, true),
    arc(4.0, 10.0, 9.0, true),
    Line(4.0, 5.0),
    Close,
]);

/// An eye struck through.
pub(in crate::ui) const EYE_OFF: Glyph = glyph(&[
    Move(2.0, 10.0),
    arc(18.0, 10.0, 8.9, true),
    arc(2.0, 10.0, 8.9, true),
    Close,
    Move(3.0, 17.0),
    Line(17.0, 3.0),
]);

/// A T with a cross at its foot: text without its formatting.
pub(in crate::ui) const PLAIN_TEXT: Glyph = glyph(&[
    Move(4.0, 4.0),
    Line(16.0, 4.0),
    Move(10.0, 4.0),
    Line(10.0, 16.0),
    Move(13.0, 13.0),
    Line(17.0, 17.0),
    Move(17.0, 13.0),
    Line(13.0, 17.0),
]);
