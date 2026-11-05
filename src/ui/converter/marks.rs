//! The marks a unit's row in the picker carries at its right edge: a clock for
//! a historical unit, two waves for an approximate one and a price tag for a
//! brand. Each is a few strokes on a 16-unit canvas, drawn in the row's quiet
//! ink; the tooltip names the same thing in words.

// -- Crate Imports --
use crate::render::{Color, Error as RenderError, Glyph, GlyphFinish, GlyphStep, LogicalRect, RenderContext};
use crate::ui::start::converter_core::UnitRef;

use GlyphStep::{Arc, Close, Line, Move};

/// A mark's side and the room between two marks.
pub(super) const MARK_SIDE: f32 = 13.0;
pub(super) const MARK_GAP: f32 = 4.0;

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph { canvas: 16.0, steps, parts: &[] }
}

/// A clockwise half arc of radius `r` to `(x, y)`.
const fn half(x: f32, y: f32, r: f32) -> GlyphStep {
    Arc { x, y, radius: r, clockwise: true, large: false }
}

/// A shallow arc across a chord of 4 to `(x, y)`, bulging up or down.
const fn wave(x: f32, y: f32, up: bool) -> GlyphStep {
    Arc { x, y, radius: 3.0, clockwise: up, large: false }
}

/// A clock face and its hands: a historical unit.
const HISTORICAL: Glyph = glyph(&[
    Move(2.5, 8.0),
    half(13.5, 8.0, 5.5),
    half(2.5, 8.0, 5.5),
    Move(8.0, 5.0),
    Line(8.0, 8.2),
    Line(10.0, 9.5),
]);

/// Two waves: an approximate unit.
const APPROXIMATE: Glyph = glyph(&[
    Move(2.0, 5.5),
    wave(6.0, 5.5, true),
    wave(10.0, 5.5, false),
    wave(14.0, 5.5, true),
    Move(2.0, 10.5),
    wave(6.0, 10.5, true),
    wave(10.0, 10.5, false),
    wave(14.0, 10.5, true),
]);

/// A price tag with its hole: a brand.
const BRAND: Glyph = glyph(&[
    Move(2.5, 2.5),
    Line(8.2, 2.5),
    Line(13.5, 7.8),
    Line(7.8, 13.5),
    Line(2.5, 8.2),
    Close,
    Move(5.4, 5.4),
    Line(5.6, 5.6),
]);

/// The marks `unit` carries, in the order of its flags.
pub(super) fn marks_of(unit: UnitRef) -> Vec<&'static Glyph> {
    [(unit.is_historical(), &HISTORICAL), (unit.is_approximate(), &APPROXIMATE), (unit.is_brand(), &BRAND)]
        .into_iter()
        .filter_map(|(carried, mark)| carried.then_some(mark))
        .collect()
}

/// The width the marks of `unit` take, none for a unit with none.
pub(super) fn marks_width(unit: UnitRef) -> f32 {
    let count = marks_of(unit).len();
    match count {
        0 => 0.0,
        count => count as f32 * MARK_SIDE + (count - 1) as f32 * MARK_GAP,
    }
}

/// Draw the marks of `unit` with their right edge at `right`, centred on
/// `middle`.
pub(super) fn draw_marks(
    context: &mut RenderContext<'_>,
    unit: UnitRef,
    (right, middle): (f32, f32),
    (ink, finish): (Color, GlyphFinish),
) -> Result<(), RenderError> {
    let mut left = right - marks_width(unit);
    for mark in marks_of(unit) {
        let bounds = LogicalRect { left, top: middle - MARK_SIDE / 2.0, right: left + MARK_SIDE, bottom: middle + MARK_SIDE / 2.0 };
        context.stroke_glyph(mark, bounds, ink, finish)?;
        left += MARK_SIDE + MARK_GAP;
    }
    Ok(())
}
