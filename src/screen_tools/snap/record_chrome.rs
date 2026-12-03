//! Where a recording's chrome goes on the desktop, in physical pixels: the
//! border's four strips, each just outside its side of the area where its
//! screen has room, else over the area's outer edge along that side, where
//! captures must leave it out; the strips join at the corners wherever they
//! lie. A strip over the area whose window Windows kept in captures is
//! never shown. The countdown's face is in the area's middle, and the
//! control bar centred under the area, else over it, else inside it at its
//! foot, always within the work area. The bar goes inside only where it is
//! left out of captures; with no room for it anywhere else, the recording
//! does not start. What the pre-record bar says about a held area is
//! decided here too.

// -- Crate Imports --
use super::record_area::{EncoderLimit, encoded_size, recorded_area};
use crate::screen_tools::{VirtualPoint, VirtualRect};

/// Where the control bar sits beside the area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarSide {
    Below,
    Above,
    Inside,
}

/// One strip of the border: where it lies, and whether that is over the
/// area, which the video would show were captures not to leave it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BorderStrip {
    pub rect: VirtualRect,
    pub inside: bool,
}

/// The border's four strips (top, bottom, left, right) round `area` on
/// `screen`, each `width` thick. A strip lies outside its side of the area
/// where the screen has room for it, else inside the area along that side.
/// The top and bottom ones span the corners, the sides run between them.
pub fn border_strips(area: VirtualRect, width: i32, screen: VirtualRect) -> [BorderStrip; 4] {
    let VirtualRect { left, top, right, bottom } = area;
    let (top_inside, left_inside) = (top - width < screen.top, left - width < screen.left);
    let (bottom_inside, right_inside) = (bottom + width > screen.bottom, right + width > screen.right);
    // Each side's band, outer edge first on the top and left, last on the
    // bottom and right.
    let top_band = if top_inside { (top, top + width) } else { (top - width, top) };
    let bottom_band = if bottom_inside { (bottom - width, bottom) } else { (bottom, bottom + width) };
    let left_band = if left_inside { (left, left + width) } else { (left - width, left) };
    let right_band = if right_inside { (right - width, right) } else { (right, right + width) };
    let (wide_left, wide_right) = (left_band.0, right_band.1);
    let (between_top, between_bottom) = (top_band.1, bottom_band.0);
    [
        BorderStrip { rect: VirtualRect { left: wide_left, top: top_band.0, right: wide_right, bottom: top_band.1 }, inside: top_inside },
        BorderStrip { rect: VirtualRect { left: wide_left, top: bottom_band.0, right: wide_right, bottom: bottom_band.1 }, inside: bottom_inside },
        BorderStrip { rect: VirtualRect { left: left_band.0, top: between_top, right: left_band.1, bottom: between_bottom }, inside: left_inside },
        BorderStrip { rect: VirtualRect { left: right_band.0, top: between_top, right: right_band.1, bottom: between_bottom }, inside: right_inside },
    ]
}

/// Whether a strip is never shown: it lies over the area and Windows did
/// not leave its window out of captures, so the video would hold it.
pub fn strip_withheld(inside: bool, excluded: bool) -> bool {
    inside && !excluded
}

/// A square of `side` centred in `area`.
pub fn centred_in(area: VirtualRect, side: i32) -> VirtualRect {
    let (middle_x, middle_y) = ((area.left + area.right) / 2, (area.top + area.bottom) / 2);
    VirtualRect { left: middle_x - side / 2, top: middle_y - side / 2, right: middle_x - side / 2 + side, bottom: middle_y - side / 2 + side }
}

/// The control bar of `size` for `area` in `work`, `border` and then `gap`
/// clear of the area outside it and `inset` from its foot inside it, which
/// only an `excluded` bar may take. None when it has nowhere to go.
pub fn bar_place(
    (area, work): (VirtualRect, VirtualRect),
    (width, height): (i32, i32),
    (border, gap, inset): (i32, i32, i32),
    excluded: bool,
) -> Option<(VirtualRect, BarSide)> {
    let below = area.bottom + border + gap;
    let above = area.top - border - gap - height;
    let (top, side) = if below + height <= work.bottom {
        (below, BarSide::Below)
    } else if above >= work.top {
        (above, BarSide::Above)
    } else if excluded {
        (area.bottom.min(work.bottom) - inset - height, BarSide::Inside)
    } else {
        return None;
    };
    let centred = (area.left + area.right) / 2 - width / 2;
    let left = centred.min(work.right - width).max(work.left);
    Some((VirtualRect { left, top: top.max(work.top), right: left + width, bottom: top.max(work.top) + height }, side))
}

/// Where a bar dragged to `bar` goes: inside the work area (of `works`)
/// holding its middle, else the nearest, and, unless `excluded`, pushed out
/// of the area and its `border` to the nearest side with room. None when
/// no side has room.
pub fn dragged_place(bar: VirtualRect, (area, border): (VirtualRect, i32), works: &[VirtualRect], excluded: bool) -> Option<VirtualRect> {
    let (width, height) = (bar.right - bar.left, bar.bottom - bar.top);
    let middle = VirtualPoint { x: (bar.left + bar.right) / 2, y: (bar.top + bar.bottom) / 2 };
    let reach = |work: &&VirtualRect| {
        let across = (work.left - middle.x).max(middle.x - work.right).max(0);
        let down = (work.top - middle.y).max(middle.y - work.bottom).max(0);
        i64::from(across) * i64::from(across) + i64::from(down) * i64::from(down)
    };
    let work = works.iter().min_by_key(reach)?;
    let clamp = |left: i32, top: i32| {
        let left = left.min(work.right - width).max(work.left);
        let top = top.min(work.bottom - height).max(work.top);
        VirtualRect { left, top, right: left + width, bottom: top + height }
    };
    let placed = clamp(bar.left, bar.top);
    let guard = VirtualRect { left: area.left - border, top: area.top - border, right: area.right + border, bottom: area.bottom + border };
    let overlaps = |rect: VirtualRect| rect.left < guard.right && guard.left < rect.right && rect.top < guard.bottom && guard.top < rect.bottom;
    if excluded || !overlaps(placed) {
        return Some(placed);
    }
    let sides = [
        clamp(placed.left, guard.bottom),
        clamp(placed.left, guard.top - height),
        clamp(guard.left - width, placed.top),
        clamp(guard.right, placed.top),
    ];
    let moved = |rect: &VirtualRect| (rect.left - placed.left).abs() + (rect.top - placed.top).abs();
    sides.into_iter().filter(|rect| !overlaps(*rect)).min_by_key(moved)
}

/// What the pre-record bar says about a held area before it is recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldNote {
    /// Under the smallest size once on its screen: Record is off.
    TooSmall,
    /// Larger than the encoder takes: it is scaled down.
    ScaledDown,
}

/// The note for `area` held on `screen`, with the encoder's `limit`; none
/// when it records as it is.
pub fn held_note(area: VirtualRect, screen: VirtualRect, limit: EncoderLimit) -> Option<HeldNote> {
    let Some(recorded) = recorded_area(area, screen) else {
        return Some(HeldNote::TooSmall);
    };
    (encoded_size(recorded.width, recorded.height, limit) != (recorded.width, recorded.height)).then_some(HeldNote::ScaledDown)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarSide, HeldNote, bar_place, border_strips, centred_in, dragged_place, held_note, strip_withheld};
    use super::super::record_area::HARDWARE_LIMIT;
    use crate::screen_tools::VirtualRect;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    const WORK: VirtualRect = VirtualRect { left: 0, top: 0, right: 1920, bottom: 1032 };
    const SCREEN: VirtualRect = VirtualRect { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn the_strips_of_an_area_in_the_middle_lie_just_outside_it_and_never_over_it() {
        let area = rect(100, 100, 500, 400);
        let strips = border_strips(area, 3, SCREEN);
        assert_eq!(strips.map(|strip| strip.rect), [rect(97, 97, 503, 100), rect(97, 400, 503, 403), rect(97, 100, 100, 400), rect(500, 100, 503, 400)]);
        for strip in strips {
            let overlaps = strip.rect.left < area.right && area.left < strip.rect.right && strip.rect.top < area.bottom && area.top < strip.rect.bottom;
            assert!(!overlaps && !strip.inside, "{strip:?} is outside the area");
        }
        assert_eq!(centred_in(area, 220), rect(190, 140, 410, 360));
    }

    #[test]
    fn the_strips_of_the_full_screen_lie_inside_it_and_join_at_the_corners() {
        let strips = border_strips(SCREEN, 3, SCREEN);
        assert_eq!(strips.map(|strip| strip.rect), [rect(0, 0, 1920, 3), rect(0, 1077, 1920, 1080), rect(0, 3, 3, 1077), rect(1917, 3, 1920, 1077)]);
        assert!(strips.iter().all(|strip| strip.inside));
    }

    #[test]
    fn a_strip_goes_inside_only_along_a_side_at_a_screen_edge() {
        let area = rect(0, 200, 600, 1080);
        let strips = border_strips(area, 3, SCREEN);
        assert_eq!(strips.map(|strip| strip.inside), [false, true, true, false]);
        assert_eq!(strips[0].rect, rect(0, 197, 603, 200), "the top strip starts at the screen's edge and ends past the right one");
        assert_eq!(strips[1].rect, rect(0, 1077, 603, 1080));
        assert_eq!(strips[2].rect, rect(0, 200, 3, 1077), "between the top strip and the bottom one");
        assert_eq!(strips[3].rect, rect(600, 200, 603, 1077));
    }

    #[test]
    fn a_strip_over_the_area_is_withheld_only_when_captures_would_hold_it() {
        assert!(strip_withheld(true, false));
        assert!(!strip_withheld(true, true));
        assert!(!strip_withheld(false, false), "outside, it shows whatever its flag");
        assert!(!strip_withheld(false, true));
    }

    #[test]
    fn the_bar_goes_below_else_above_else_inside_and_only_inside_when_left_out_of_captures() {
        let size = (400, 44);
        let below = bar_place((rect(600, 100, 1200, 700), WORK), size, (3, 8, 16), true);
        assert_eq!(below, Some((rect(700, 711, 1100, 755), BarSide::Below)), "centred, 8 clear of the border");
        let above = bar_place((rect(600, 300, 1200, 1000), WORK), size, (3, 8, 16), true);
        assert_eq!(above, Some((rect(700, 245, 1100, 289), BarSide::Above)));
        let whole = rect(3, 3, 1917, 1077);
        assert_eq!(bar_place((whole, WORK), size, (3, 8, 16), true), Some((rect(760, 972, 1160, 1016), BarSide::Inside)));
        assert_eq!(bar_place((whole, WORK), size, (3, 8, 16), false), None, "never inside where it would be recorded");
    }

    #[test]
    fn the_bar_stays_in_the_work_area_beside_an_area_at_a_screen_side() {
        let (placed, side) = bar_place((rect(0, 100, 200, 300), WORK), (400, 44), (3, 8, 16), true).expect("placed");
        assert_eq!((placed.left, side), (0, BarSide::Below));
        let (placed, _) = bar_place((rect(1800, 100, 1920, 300), WORK), (400, 44), (3, 8, 16), true).expect("placed");
        assert_eq!(placed.right, 1920);
    }

    #[test]
    fn a_dragged_bar_stays_in_a_work_area_and_out_of_the_area_unless_left_out_of_captures() {
        let other = rect(1920, 0, 3840, 1040);
        let works = [WORK, other];
        let area = rect(400, 300, 1400, 900);
        let free = rect(100, 100, 500, 160);
        assert_eq!(dragged_place(free, (area, 3), &works, false), Some(rect(100, 100, 500, 160)), "clear of it: as dropped");
        assert_eq!(dragged_place(rect(1800, 1000, 2200, 1060), (rect(0, 0, 10, 10), 3), &works, false), Some(rect(1920, 980, 2320, 1040)), "kept in the work area holding its middle");
        assert_eq!(dragged_place(rect(3900, 500, 4300, 560), (rect(0, 0, 10, 10), 3), &works, false), Some(rect(3440, 500, 3840, 560)), "off every screen: the nearest");
        let over = rect(700, 880, 1100, 940);
        assert_eq!(dragged_place(over, (area, 3), &works, true), Some(over), "left out of captures, it may sit inside");
        assert_eq!(dragged_place(over, (area, 3), &works, false), Some(rect(700, 903, 1100, 963)), "pushed out below, the nearest side");
        assert_eq!(dragged_place(over, (rect(0, 0, 1920, 1032), 3), &[WORK], false), None, "no side has room");
    }

    #[test]
    fn a_held_area_is_noted_too_small_or_scaled_down() {
        assert_eq!(held_note(rect(100, 100, 740, 580), SCREEN, HARDWARE_LIMIT), None);
        assert_eq!(held_note(rect(100, 100, 150, 500), SCREEN, HARDWARE_LIMIT), Some(HeldNote::TooSmall));
        assert_eq!(held_note(SCREEN, SCREEN, HARDWARE_LIMIT), None, "the full screen records as it is");
        let wide = rect(0, 0, 7680, 4320);
        assert_eq!(held_note(wide, wide, HARDWARE_LIMIT), Some(HeldNote::ScaledDown));
    }
}
