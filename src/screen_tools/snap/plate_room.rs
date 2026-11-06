//! Whether the plate naming a lit element may stand above it. The plate
//! covers a strip over the outline, its own height and its gap; where that
//! strip holds ink, which is the element's own label as a rule (a field's
//! name over the field), the plate stands under the outline instead. Ink is
//! two neighbouring pixels along a row a visible step apart, so a flat fill
//! or a soft gradient holds none. The strip reads from the frozen frame only.

// -- Crate Imports --
use super::super::session::frame_set::{Frame, PixelSource, VirtualPoint, VirtualRect};
use super::box_edges::{EDGE_STEP, dips_to_pixels};

/// The strip the plate covers above an outline, in DIPs: its height and gap.
const PLATE_ROOM: u32 = 32;

/// The rows just over the outline left out, in DIPs: its own stroke and shadow.
const OUTLINE_ROOM: u32 = 2;

/// The widest stretch of the strip read, in DIPs: past it the plate has ended.
const WIDEST_STRIP: u32 = 400;

/// Whether the strip over `area` on `frame` holds ink. A strip off the
/// screen holds none.
pub(super) fn ink_above<Pixels: AsRef<[u8]>>(frame: &Frame<Pixels>, area: VirtualRect) -> bool {
    let (bounds, dpi) = (frame.bounds(), frame.dpi());
    let top = (area.top - dips_to_pixels(PLATE_ROOM, dpi)).max(bounds.top);
    let bottom = (area.top - dips_to_pixels(OUTLINE_ROOM, dpi)).min(bounds.bottom);
    let left = area.left.max(bounds.left);
    let right = area.right.min(area.left + dips_to_pixels(WIDEST_STRIP, dpi)).min(bounds.right);
    let step = |first: VirtualPoint, second: VirtualPoint| match (frame.pixel(first), frame.pixel(second)) {
        (Some(one), Some(other)) => {
            let channels = [(one.red, other.red), (one.green, other.green), (one.blue, other.blue)];
            channels.iter().map(|(first, second)| first.abs_diff(*second)).max().unwrap_or(0)
        }
        _ => 0,
    };
    (top..bottom).any(|y| (left + 1..right).any(|x| step(VirtualPoint { x: x - 1, y }, VirtualPoint { x, y }) >= EDGE_STEP))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::ink_above;
    use crate::screen_tools::session::frame_set::{Pixel, VirtualRect};
    use crate::screen_tools::test_support::{GREY, ORANGE, painted};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    #[test]
    fn a_label_over_a_field_is_ink_and_a_flat_fill_or_the_screen_s_top_is_none() {
        let field = area(100, 200, 400, 236);
        let label = (area(104, 180, 160, 192), ORANGE);
        let labelled = painted((0, 0), (600, 400), 96, GREY, &[label, (field, ORANGE)]);
        assert!(ink_above(&labelled, field), "the field's label");
        let bare = painted((0, 0), (600, 400), 96, GREY, &[(field, ORANGE)]);
        assert!(!ink_above(&bare, field), "a flat fill above");
        assert!(!ink_above(&bare, area(100, 0, 400, 36)), "no strip at the top of the screen");
        let far = painted((0, 0), (600, 400), 96, GREY, &[(area(104, 140, 160, 152), ORANGE), (field, ORANGE)]);
        assert!(!ink_above(&far, field), "ink past the plate's room is none");
    }

    #[test]
    fn a_step_of_6_is_ink_and_a_step_of_5_is_none() {
        let field = (area(100, 200, 400, 236), ORANGE);
        let label = |grey: u8| (area(104, 180, 160, 192), Pixel { red: grey, green: grey, blue: grey });
        assert_eq!((GREY.red, GREY.green, GREY.blue), (40, 40, 40));
        assert!(ink_above(&painted((0, 0), (600, 400), 96, GREY, &[label(46), field]), field.0));
        assert!(!ink_above(&painted((0, 0), (600, 400), 96, GREY, &[label(45), field]), field.0));
    }

    #[test]
    fn a_soft_gradient_above_holds_no_ink() {
        let shades: Vec<(VirtualRect, Pixel)> = (0..60)
            .map(|column| {
                let grey = (80 + column * 2) as u8;
                (area(100 + column * 5, 150, 105 + column * 5, 200), Pixel { red: grey, green: grey, blue: grey })
            })
            .collect();
        let frame = painted((0, 0), (600, 400), 96, GREY, &shades);
        assert!(!ink_above(&frame, area(110, 200, 390, 236)));
    }
}
