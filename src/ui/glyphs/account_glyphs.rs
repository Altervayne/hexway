//! The account's and the power menu's own glyphs, on the set's 20-unit
//! canvas: Switch user (a person and two arrows passing), Sleep (a crescent
//! on the power glyph's circle, bitten by the same circle moved up and right)
//! and Hibernate (a smaller crescent resting on a line).

// -- Crate Imports --
use crate::render::{Glyph, GlyphStep};

use GlyphStep::{Arc, Close, Line, Move};

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph { canvas: 20.0, steps, parts: &[] }
}

/// An arc of radius `r` to `(x, y)`.
const fn arc(x: f32, y: f32, r: f32, clockwise: bool, large: bool) -> GlyphStep {
    Arc {
        x,
        y,
        radius: r,
        clockwise,
        large,
    }
}

pub(in crate::ui) const SWITCH_USER: Glyph = glyph(&[
    Move(5.0, 6.5),
    arc(10.0, 6.5, 2.5, true, false),
    arc(5.0, 6.5, 2.5, true, false),
    Move(2.5, 16.0),
    arc(12.5, 16.0, 5.0, true, false),
    Move(12.5, 4.0),
    Line(17.5, 4.0),
    Move(15.5, 2.0),
    Line(17.5, 4.0),
    Line(15.5, 6.0),
    Move(17.5, 10.0),
    Line(12.5, 10.0),
    Move(14.5, 8.0),
    Line(12.5, 10.0),
    Line(14.5, 12.0),
]);

pub(in crate::ui) const SLEEP: Glyph = glyph(&[
    Move(7.5, 4.0),
    arc(16.0, 12.5, 6.5, false, true),
    arc(7.5, 4.0, 6.5, true, false),
    Close,
]);

pub(in crate::ui) const HIBERNATE: Glyph = glyph(&[
    Move(8.12, 3.37),
    arc(14.63, 9.88, 5.0, false, true),
    arc(8.12, 3.37, 5.0, true, false),
    Close,
    Move(4.5, 17.5),
    Line(15.5, 17.5),
]);
