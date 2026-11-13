//! The modules history's glyphs, on the same 20-unit canvas as the other
//! tool glyphs.

// -- Crate Imports --
use crate::render::{Glyph, GlyphStep};

use GlyphStep::{Arc, Line, Move};

/// A clock face with its hands inside an arrow that turns back: the history.
pub(in crate::ui) const HISTORY: Glyph = Glyph {
    canvas: 20.0,
    steps: &[
        Move(3.2, 8.0),
        Arc { x: 3.0, y: 10.0, radius: 7.0, clockwise: true, large: true },
        Move(3.0, 4.5),
        Line(3.2, 8.0),
        Line(6.5, 7.8),
        Move(10.0, 6.5),
        Line(10.0, 10.5),
        Line(12.8, 12.0),
    ],
    parts: &[],
};

/// Three rules one under another: the list view.
pub(in crate::ui) const LIST: Glyph = Glyph {
    canvas: 20.0,
    steps: &[
        Move(3.5, 5.0),
        Line(16.5, 5.0),
        Move(3.5, 10.0),
        Line(16.5, 10.0),
        Move(3.5, 15.0),
        Line(16.5, 15.0),
    ],
    parts: &[],
};
