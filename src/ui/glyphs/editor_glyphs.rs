//! The Hexsnap editor's glyphs, on the same 20-unit canvas as the other tool
//! glyphs: one for each of the ten tools, the Line toggle's stroke, the note
//! under Mosaic and the zoom's out. The ellipse is a stadium (two half arcs
//! and two lines), since a glyph arc is circular.

// -- Crate Imports --
use crate::render::{Glyph, GlyphStep};

use GlyphStep::{Arc, Close, Line, Move};

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph { canvas: 20.0, steps, parts: &[] }
}

/// A clockwise half arc of radius `r` to `(x, y)`.
const fn half(x: f32, y: f32, r: f32) -> GlyphStep {
    Arc { x, y, radius: r, clockwise: true, large: false }
}

/// A pointer arrow.
pub(in crate::ui) const SELECT: Glyph = glyph(&[
    Move(5.0, 3.0),
    Line(5.0, 15.5),
    Line(8.5, 12.5),
    Line(11.0, 17.0),
    Line(13.0, 16.0),
    Line(10.7, 11.6),
    Line(15.0, 11.3),
    Close,
]);

/// A pen's nib.
pub(in crate::ui) const PEN: Glyph = glyph(&[
    Move(4.0, 16.0),
    Line(5.0, 12.0),
    Line(13.5, 3.5),
    Line(16.5, 6.5),
    Line(8.0, 15.0),
    Close,
    Move(11.5, 5.5),
    Line(14.5, 8.5),
]);

/// A chisel marker over its stroke.
pub(in crate::ui) const HIGHLIGHTER: Glyph = glyph(&[
    Move(4.5, 12.5),
    Line(11.5, 5.0),
    Line(15.5, 9.0),
    Line(8.5, 16.0),
    Line(4.5, 16.0),
    Close,
    Move(9.0, 7.5),
    Line(13.0, 11.5),
    Move(3.0, 18.0),
    Line(11.0, 18.0),
]);

/// A diagonal shaft with an open head.
pub(in crate::ui) const ARROW: Glyph =
    glyph(&[Move(4.0, 16.0), Line(15.0, 5.0), Move(8.0, 5.0), Line(15.0, 5.0), Line(15.0, 12.0)]);

/// A bare diagonal: the arrow with no head.
pub(in crate::ui) const LINE: Glyph = glyph(&[Move(4.0, 16.0), Line(16.0, 4.0)]);

/// A rectangle with square corners.
pub(in crate::ui) const RECTANGLE: Glyph =
    glyph(&[Move(3.5, 5.0), Line(16.5, 5.0), Line(16.5, 15.0), Line(3.5, 15.0), Close]);

/// A stadium: two half arcs joined by two lines.
pub(in crate::ui) const ELLIPSE: Glyph = glyph(&[
    Move(6.5, 5.0),
    Line(13.5, 5.0),
    half(13.5, 15.0, 5.0),
    Line(6.5, 15.0),
    half(6.5, 5.0, 5.0),
    Close,
]);

/// A T.
pub(in crate::ui) const TEXT: Glyph =
    glyph(&[Move(4.0, 5.0), Line(16.0, 5.0), Move(10.0, 5.0), Line(10.0, 16.0), Move(7.5, 16.0), Line(12.5, 16.0)]);

/// A flat-top hexagon with a 1.
pub(in crate::ui) const STEP: Glyph = glyph(&[
    Move(6.0, 4.0),
    Line(14.0, 4.0),
    Line(17.5, 10.0),
    Line(14.0, 16.0),
    Line(6.0, 16.0),
    Line(2.5, 10.0),
    Close,
    Move(9.0, 8.5),
    Line(10.5, 7.5),
    Line(10.5, 13.0),
]);

/// A square hatched by three evenly spaced diagonals. The square sits on even
/// units, so its edges land on whole device pixels at 100 and 150 percent,
/// and each diagonal ends on its inner edge (one unit in, the widest half
/// stroke), so no cap crosses the outline.
pub(in crate::ui) const HIDE: Glyph = glyph(&[
    Move(4.0, 4.0),
    Line(16.0, 4.0),
    Line(16.0, 16.0),
    Line(4.0, 16.0),
    Close,
    Move(5.0, 10.0),
    Line(10.0, 5.0),
    Move(5.0, 15.0),
    Line(15.0, 5.0),
    Move(10.0, 15.0),
    Line(15.0, 10.0),
]);

/// Two overlapping L brackets.
pub(in crate::ui) const CROP: Glyph = glyph(&[
    Move(6.0, 2.5),
    Line(6.0, 14.0),
    Line(17.5, 14.0),
    Move(2.5, 6.0),
    Line(14.0, 6.0),
    Line(14.0, 17.5),
]);

/// A triangle with a mark in it: the note under Mosaic.
pub(in crate::ui) const WARNING: Glyph = glyph(&[
    Move(10.0, 3.5),
    Line(17.5, 16.5),
    Line(2.5, 16.5),
    Close,
    Move(10.0, 8.0),
    Line(10.0, 12.0),
    Move(10.0, 14.2),
    Line(10.0, 14.4),
]);

/// A short rule: the zoom's out.
pub(in crate::ui) const MINUS: Glyph = glyph(&[Move(5.0, 10.0), Line(15.0, 10.0)]);

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ARROW, CROP, ELLIPSE, HIDE, HIGHLIGHTER, LINE, MINUS, PEN, RECTANGLE, SELECT, STEP, TEXT, WARNING,
    };
    use crate::render::{Glyph, GlyphStep};

    /// Every end point a glyph's steps reach.
    fn points(glyph: &Glyph) -> Vec<(f32, f32)> {
        glyph
            .steps
            .iter()
            .filter_map(|step| match *step {
                GlyphStep::Move(x, y) | GlyphStep::Line(x, y) | GlyphStep::Arc { x, y, .. } => Some((x, y)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn every_glyph_lies_inside_its_canvas_and_leaves_room_for_the_stroke() {
        let all = [SELECT, PEN, HIGHLIGHTER, ARROW, LINE, RECTANGLE, ELLIPSE, TEXT, STEP, HIDE, CROP, WARNING, MINUS];
        for glyph in all {
            assert_eq!(glyph.canvas, 20.0);
            assert!(!glyph.steps.is_empty());
            for (x, y) in points(&glyph) {
                assert!((2.0..=18.0).contains(&x) && (2.0..=18.0).contains(&y), "({x}, {y}) of {glyph:?}");
            }
        }
    }

    #[test]
    fn hide_s_hatch_lines_are_evenly_spaced_diagonals_inside_the_square_s_inner_edge() {
        use crate::render::DpiScale;
        let ends = points(&HIDE);
        let (outline, hatch) = ends.split_at(4);
        let (left, top) = outline[0];
        let (right, bottom) = outline[2];
        assert_eq!((left, top, right, bottom), (4.0, 4.0, 16.0, 16.0));
        // The rail draws the 20-unit canvas 20 DIPs across: a unit is a DIP.
        let scales = [96, 144, 192].map(DpiScale::from_dots_per_inch);
        let half = scales.iter().map(|scale| scale.glyph_stroke() / 2.0).fold(0.0, f32::max);
        for (x, y) in hatch {
            assert!((left + half..=right - half).contains(x) && (top + half..=bottom - half).contains(y), "({x}, {y}) past the inner edge");
        }
        for line in hatch.chunks(2) {
            let ((x1, y1), (x2, y2)) = (line[0], line[1]);
            assert_eq!(x2 - x1, y1 - y2, "a 45 degree diagonal");
        }
        let sums: Vec<f32> = hatch.chunks(2).map(|line| line[0].0 + line[0].1).collect();
        assert_eq!(sums.len(), 3);
        let step = sums[1] - sums[0];
        assert_eq!(sums[2] - sums[1], step, "evenly spaced");
        let (near, far) = (left + top + half * 2.0, right + bottom - half * 2.0);
        assert_eq!((sums[0] - near, far - sums[2]), (step, step), "as far from the inner corners as from each other");
        for scale in &scales[..2] {
            let pixel = scale.device_pixel();
            for edge in [left, top, right, bottom] {
                let outer = (edge - scale.glyph_stroke() / 2.0) / pixel;
                assert!((outer - outer.round()).abs() < 1e-3, "edge {edge} off the pixel grid at {pixel}");
            }
        }
    }

    #[test]
    fn the_stadium_arcs_span_its_height_and_every_path_starts_with_a_move() {
        let arcs: Vec<_> = ELLIPSE
            .steps
            .iter()
            .filter(|step| matches!(step, GlyphStep::Arc { radius, .. } if *radius == 5.0))
            .collect();
        assert_eq!(arcs.len(), 2, "two half arcs of the 10 tall stadium");
        for glyph in [SELECT, PEN, HIGHLIGHTER, ARROW, LINE, RECTANGLE, ELLIPSE, TEXT, STEP, HIDE, CROP, WARNING, MINUS] {
            assert!(matches!(glyph.steps[0], GlyphStep::Move(..)));
        }
    }
}
