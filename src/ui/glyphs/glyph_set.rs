//! Start's glyphs: monoline drawings on a 20-unit canvas. Circles are two half
//! arcs. A glyph with a console variant has it beside the premium one.

// -- Crate Imports --
use crate::render::{Glyph, GlyphStep};

use GlyphStep::{Arc, Close, Line, Move};

/// A clockwise half arc of radius `r` to `(x, y)`.
const fn half(x: f32, y: f32, r: f32) -> GlyphStep {
    Arc {
        x,
        y,
        radius: r,
        clockwise: true,
        large: false,
    }
}

/// A clockwise rounded corner of radius 2 to `(x, y)`.
const fn corner(x: f32, y: f32) -> GlyphStep {
    Arc {
        x,
        y,
        radius: 2.0,
        clockwise: true,
        large: false,
    }
}

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph {
        canvas: 20.0,
        steps,
        parts: &[],
    }
}

pub(in crate::ui) const SEARCH: Glyph = glyph(&[
    Move(3.0, 8.5),
    half(14.0, 8.5, 5.5),
    half(3.0, 8.5, 5.5),
    Move(12.6, 12.6),
    Line(17.0, 17.0),
]);

pub(in crate::ui) const PROMPT: Glyph = glyph(&[Move(5.0, 4.5), Line(11.5, 10.0), Line(5.0, 15.5)]);

pub(in crate::ui) const LOCK: Glyph = glyph(&[
    Move(4.5, 9.0),
    Line(15.5, 9.0),
    Line(15.5, 17.0),
    Line(4.5, 17.0),
    Close,
    Move(7.0, 9.0),
    Line(7.0, 6.5),
    half(13.0, 6.5, 3.0),
    Line(13.0, 9.0),
]);

pub(in crate::ui) const DESKTOP: Glyph = glyph(&[
    Move(2.5, 3.5),
    Line(17.5, 3.5),
    Line(17.5, 13.5),
    Line(2.5, 13.5),
    Close,
    Move(10.0, 13.5),
    Line(10.0, 16.5),
    Move(6.5, 16.5),
    Line(13.5, 16.5),
]);

/// A viewfinder: four corner brackets round a small hexagon.
pub(in crate::ui) const CAPTURE: Glyph = glyph(&[
    Move(2.0, 7.0),
    Line(2.0, 3.0),
    Line(6.0, 3.0),
    Move(14.0, 3.0),
    Line(18.0, 3.0),
    Line(18.0, 7.0),
    Move(18.0, 13.0),
    Line(18.0, 17.0),
    Line(14.0, 17.0),
    Move(6.0, 17.0),
    Line(2.0, 17.0),
    Line(2.0, 13.0),
    Move(8.0, 10.0),
    Line(9.0, 8.3),
    Line(11.0, 8.3),
    Line(12.0, 10.0),
    Line(11.0, 11.7),
    Line(9.0, 11.7),
    Close,
]);

pub(in crate::ui) const SETTINGS: Glyph = glyph(&[
    Move(5.0, 10.0),
    half(15.0, 10.0, 5.0),
    half(5.0, 10.0, 5.0),
    Move(8.0, 10.0),
    half(12.0, 10.0, 2.0),
    half(8.0, 10.0, 2.0),
    Move(15.6, 10.0),
    Line(17.6, 10.0),
    Move(13.96, 13.96),
    Line(15.37, 15.37),
    Move(10.0, 15.6),
    Line(10.0, 17.6),
    Move(6.04, 13.96),
    Line(4.63, 15.37),
    Move(4.4, 10.0),
    Line(2.4, 10.0),
    Move(6.04, 6.04),
    Line(4.63, 4.63),
    Move(10.0, 4.4),
    Line(10.0, 2.4),
    Move(13.96, 6.04),
    Line(15.37, 4.63),
]);

/// Hexway's settings: a pointy-top hexagonal nut, its corners rounded, set
/// apart from Windows' cog.
pub(in crate::ui) const HEXWAY_SETTINGS: Glyph = glyph(&[
    Move(11.0, 2.58),
    Line(15.93, 5.42),
    corner(16.93, 7.15),
    Line(16.93, 12.85),
    corner(15.93, 14.58),
    Line(11.0, 17.42),
    corner(9.0, 17.42),
    Line(4.07, 14.58),
    corner(3.07, 12.85),
    Line(3.07, 7.15),
    corner(4.07, 5.42),
    Line(9.0, 2.58),
    corner(11.0, 2.58),
    Close,
    Move(7.25, 10.0),
    half(12.75, 10.0, 2.75),
    half(7.25, 10.0, 2.75),
]);

pub(in crate::ui) const HEXWAY_SETTINGS_CONSOLE: Glyph = glyph(&[
    Move(10.0, 2.5),
    Line(16.5, 6.25),
    Line(16.5, 13.75),
    Line(10.0, 17.5),
    Line(3.5, 13.75),
    Line(3.5, 6.25),
    Close,
    Move(7.5, 10.0),
    half(12.5, 10.0, 2.5),
    half(7.5, 10.0, 2.5),
]);

pub(in crate::ui) const POWER: Glyph = glyph(&[
    Move(13.25, 4.87),
    Arc {
        x: 6.75,
        y: 4.87,
        radius: 6.5,
        clockwise: true,
        large: true,
    },
    Move(10.0, 2.5),
    Line(10.0, 9.0),
]);

pub(in crate::ui) const RESTART: Glyph = glyph(&[
    Move(11.13, 3.6),
    Arc {
        x: 5.02,
        y: 5.82,
        radius: 6.5,
        clockwise: true,
        large: true,
    },
    Move(11.0, 1.5),
    Line(11.2, 3.7),
    Line(9.0, 4.0),
]);

pub(in crate::ui) const SIGN_OUT: Glyph = glyph(&[
    Move(9.0, 3.0),
    Line(3.5, 3.0),
    Line(3.5, 17.0),
    Line(9.0, 17.0),
    Move(8.0, 10.0),
    Line(17.0, 10.0),
    Move(14.0, 7.0),
    Line(17.0, 10.0),
    Line(14.0, 13.0),
]);

pub(in crate::ui) const PERSON: Glyph = glyph(&[
    Move(6.8, 7.0),
    half(13.2, 7.0, 3.2),
    half(6.8, 7.0, 3.2),
    Move(3.5, 17.0),
    half(16.5, 17.0, 6.5),
]);

pub(in crate::ui) const BOLT: Glyph = glyph(&[
    Move(11.0, 2.5),
    Line(4.5, 11.0),
    Line(9.5, 11.0),
    Line(8.5, 17.5),
    Line(15.5, 8.5),
    Line(10.5, 8.5),
    Close,
]);

pub(in crate::ui) const GLOBE: Glyph = glyph(&[
    Move(3.0, 10.0),
    half(17.0, 10.0, 7.0),
    half(3.0, 10.0, 7.0),
    Move(3.0, 10.0),
    Line(17.0, 10.0),
    Move(10.0, 3.0),
    Line(10.0, 17.0),
]);

pub(in crate::ui) const PAGE: Glyph = glyph(&[
    Move(5.0, 2.5),
    Line(12.0, 2.5),
    Line(15.5, 6.0),
    Line(15.5, 17.5),
    Line(5.0, 17.5),
    Close,
    Move(12.0, 2.5),
    Line(12.0, 6.0),
    Line(15.5, 6.0),
    Move(7.5, 10.0),
    Line(13.0, 10.0),
    Move(7.5, 13.0),
    Line(13.0, 13.0),
]);

/// Two linked plates: a routine.
pub(in crate::ui) const SEQUENCE: Glyph = glyph(&[
    Move(2.5, 7.0),
    Line(10.5, 7.0),
    Line(10.5, 13.0),
    Line(2.5, 13.0),
    Close,
    Move(9.5, 7.0),
    Line(17.5, 7.0),
    Line(17.5, 13.0),
    Line(9.5, 13.0),
    Close,
]);

pub(in crate::ui) const APPS: Glyph = glyph(&[
    Move(3.5, 3.5),
    Line(8.5, 3.5),
    Line(8.5, 8.5),
    Line(3.5, 8.5),
    Close,
    Move(11.5, 3.5),
    Line(16.5, 3.5),
    Line(16.5, 8.5),
    Line(11.5, 8.5),
    Close,
    Move(3.5, 11.5),
    Line(8.5, 11.5),
    Line(8.5, 16.5),
    Line(3.5, 16.5),
    Close,
    Move(11.5, 11.5),
    Line(16.5, 11.5),
    Line(16.5, 16.5),
    Line(11.5, 16.5),
    Close,
]);
