//! The screen tools' glyphs: the ruler, the snapping magnet and the box, the
//! colour picker's dropper, and Hexsnap's kinds, modes and delay, on the
//! same 20-unit canvas as Start's other glyphs. Circles are two half arcs.

// -- Crate Imports --
use crate::render::{Glyph, GlyphStep};

use GlyphStep::{Arc, Close, Line, Move};

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph {
        canvas: 20.0,
        steps,
        parts: &[],
    }
}

/// A clockwise half arc of radius `r` to `(x, y)`.
const fn half(x: f32, y: f32, r: f32) -> GlyphStep {
    Arc { x, y, radius: r, clockwise: true, large: false }
}

/// A counter-clockwise half arc of radius `r` to `(x, y)`: from the left, round the bottom.
const fn under(x: f32, y: f32, r: f32) -> GlyphStep {
    Arc { x, y, radius: r, clockwise: false, large: false }
}

/// A camera: its body and the lens.
pub(in crate::ui) const PHOTO: Glyph = glyph(&[
    Move(2.5, 6.5),
    Line(6.0, 6.5),
    Line(7.5, 4.5),
    Line(12.5, 4.5),
    Line(14.0, 6.5),
    Line(17.5, 6.5),
    Line(17.5, 15.5),
    Line(2.5, 15.5),
    Close,
    Move(7.0, 11.0),
    half(13.0, 11.0, 3.0),
    half(7.0, 11.0, 3.0),
]);

/// A film camera: its body and the lens cone.
pub(in crate::ui) const VIDEO: Glyph = glyph(&[
    Move(2.5, 5.5),
    Line(12.5, 5.5),
    Line(12.5, 14.5),
    Line(2.5, 14.5),
    Close,
    Move(12.5, 9.0),
    Line(17.5, 6.0),
    Line(17.5, 14.0),
    Line(12.5, 11.0),
    Close,
]);

/// Four corner brackets: an area.
pub(in crate::ui) const REGION: Glyph = glyph(&[
    Move(3.0, 7.0),
    Line(3.0, 3.0),
    Line(7.0, 3.0),
    Move(13.0, 3.0),
    Line(17.0, 3.0),
    Line(17.0, 7.0),
    Move(17.0, 13.0),
    Line(17.0, 17.0),
    Line(13.0, 17.0),
    Move(7.0, 17.0),
    Line(3.0, 17.0),
    Line(3.0, 13.0),
]);

/// Two screens side by side on their stands.
pub(in crate::ui) const ALL_SCREENS: Glyph = glyph(&[
    Move(1.5, 5.0),
    Line(9.0, 5.0),
    Line(9.0, 12.0),
    Line(1.5, 12.0),
    Close,
    Move(11.0, 5.0),
    Line(18.5, 5.0),
    Line(18.5, 12.0),
    Line(11.0, 12.0),
    Close,
    Move(4.0, 15.5),
    Line(6.5, 15.5),
    Move(13.5, 15.5),
    Line(16.0, 15.5),
]);

/// A clock face and its hands: a delay.
pub(in crate::ui) const CLOCK: Glyph = glyph(&[
    Move(3.0, 10.0),
    half(17.0, 10.0, 7.0),
    half(3.0, 10.0, 7.0),
    Move(10.0, 6.0),
    Line(10.0, 10.0),
    Line(13.0, 12.0),
]);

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

/// A horseshoe magnet, open end up: its outer and inner U are half arcs, and
/// a line across each leg marks the pole.
pub(in crate::ui) const MAGNET: Glyph = glyph(&[
    Move(3.0, 2.5),
    Line(3.0, 10.5),
    under(17.0, 10.5, 7.0),
    Line(17.0, 2.5),
    Move(7.0, 2.5),
    Line(7.0, 10.5),
    under(13.0, 10.5, 3.0),
    Line(13.0, 2.5),
    Move(3.0, 2.5),
    Line(7.0, 2.5),
    Move(13.0, 2.5),
    Line(17.0, 2.5),
    Move(3.0, 6.0),
    Line(7.0, 6.0),
    Move(13.0, 6.0),
    Line(17.0, 6.0),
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

/// The pointer: an arrow, its tip at the top left.
pub(in crate::ui) const POINTER: Glyph = glyph(&[
    Move(5.0, 3.0),
    Line(5.0, 15.5),
    Line(8.5, 12.5),
    Line(10.8, 17.0),
    Line(12.8, 16.0),
    Line(10.6, 11.6),
    Line(15.0, 11.6),
    Close,
]);

/// The pointer struck through: hidden.
pub(in crate::ui) const POINTER_HIDDEN: Glyph = glyph(&[
    Move(5.0, 3.0),
    Line(5.0, 15.5),
    Line(8.5, 12.5),
    Line(10.8, 17.0),
    Line(12.8, 16.0),
    Line(10.6, 11.6),
    Line(15.0, 11.6),
    Close,
    Move(3.0, 17.0),
    Line(17.0, 3.0),
]);

/// A click: a smaller arrow whose tip sits in a ring that opens toward the
/// arrow's body.
pub(in crate::ui) const CLICKS: Glyph = glyph(&[
    Move(7.0, 7.0),
    Line(7.0, 16.0),
    Line(9.3, 14.0),
    Line(10.8, 17.5),
    Line(12.4, 16.8),
    Line(11.0, 13.4),
    Line(14.0, 13.4),
    Close,
    Move(6.05, 12.4),
    Arc { x: 12.4, y: 7.95, radius: 5.5, clockwise: true, large: true },
]);

/// A rectangle measured whole.
pub(in crate::ui) const BOX: Glyph = glyph(&[Move(3.0, 5.0), Line(17.0, 5.0), Line(17.0, 15.0), Line(3.0, 15.0), Close]);

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::MAGNET;
    use crate::render::GlyphStep;

    #[test]
    fn the_magnet_sits_on_the_canvas_with_its_arcs_as_half_circles_and_its_legs_mirrored() {
        let mut at = (0.0f32, 0.0f32);
        let mut lowest = 0.0f32;
        let (mut xs, mut ys) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN));
        for step in MAGNET.steps {
            match *step {
                GlyphStep::Move(x, y) | GlyphStep::Line(x, y) => at = (x, y),
                GlyphStep::Arc { x, y, radius, clockwise, large } => {
                    assert_eq!(((x - at.0).abs(), y - at.1), (2.0 * radius, 0.0), "a half circle across its chord");
                    assert!(!clockwise && !large, "round the bottom, the short way");
                    lowest = lowest.max(y + radius);
                    at = (x, y);
                }
                GlyphStep::Close => {}
            }
            xs = (xs.0.min(at.0), xs.1.max(at.0));
            ys = (ys.0.min(at.1), ys.1.max(at.1));
        }
        assert_eq!(MAGNET.canvas, 20.0);
        assert!(xs.0 >= 1.0 && xs.1 <= 19.0 && ys.0 >= 1.0 && lowest.max(ys.1) <= 19.0, "{xs:?} {ys:?} {lowest}");
        assert_eq!(xs.0 + xs.1, 20.0, "centred across");
        assert_eq!(ys.0 + lowest, 20.0, "centred down, the arc's bottom included");
    }
}
