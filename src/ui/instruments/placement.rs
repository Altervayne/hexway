//! Where the instruments' plates go on a screen, in its DIPs: beside the
//! pointer and flipped to its other side near the screen's right or bottom
//! edge, kept inside the screen, over a box's corner or inside it where
//! there is no room above, and the instrument bar centred at the top of the
//! work area. Placements jump; they never glide.

// -- Crate Imports --
use crate::render::{LogicalPoint, LogicalRect, LogicalSize};

/// A plate beside a point, and which ways it flipped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct Beside {
    pub(in crate::ui) origin: LogicalPoint,
    pub(in crate::ui) flipped_left: bool,
    pub(in crate::ui) flipped_up: bool,
}

/// A plate of `size` `offset` right of and below `anchor`, flipped to its
/// left, or above it, where it would come within `margin` of `area`'s right
/// or bottom edge.
pub(in crate::ui) fn beside(anchor: LogicalPoint, offset: f32, size: LogicalSize, area: LogicalRect, margin: f32) -> Beside {
    let flipped_left = anchor.x + offset + size.width > area.right - margin;
    let flipped_up = anchor.y + offset + size.height > area.bottom - margin;
    let x = if flipped_left { anchor.x - offset - size.width } else { anchor.x + offset };
    let y = if flipped_up { anchor.y - offset - size.height } else { anchor.y + offset };
    Beside { origin: LogicalPoint { x, y }, flipped_left, flipped_up }
}

/// `origin` moved so a plate of `size` stays `margin` inside `area`.
pub(in crate::ui) fn kept_inside(origin: LogicalPoint, size: LogicalSize, area: LogicalRect, margin: f32) -> LogicalPoint {
    let x = origin.x.min(area.right - margin - size.width).max(area.left + margin);
    let y = origin.y.min(area.bottom - margin - size.height).max(area.top + margin);
    LogicalPoint { x, y }
}

/// A plate of `size` over the top-left corner of `framed`, `gap` above it,
/// or `gap` inside that corner where `area` has no room above.
pub(in crate::ui) fn over_corner(framed: LogicalRect, size: LogicalSize, gap: f32, area: LogicalRect) -> LogicalPoint {
    let above = framed.top - gap - size.height;
    match above < area.top {
        true => LogicalPoint { x: framed.left + gap, y: framed.top + gap },
        false => LogicalPoint { x: framed.left, y: above },
    }
}

/// A plate `width` wide, centred on `work_area` and `gap` below its top.
pub(in crate::ui) fn centred_at_top(work_area: LogicalRect, width: f32, gap: f32) -> LogicalPoint {
    LogicalPoint { x: ((work_area.left + work_area.right - width) / 2.0).round(), y: work_area.top + gap }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{beside, centred_at_top, kept_inside, over_corner};
    use crate::render::{LogicalPoint, LogicalRect, LogicalSize};

    const SCREEN: LogicalRect = LogicalRect { left: 0.0, top: 0.0, right: 1280.0, bottom: 720.0 };
    const LABEL: LogicalSize = LogicalSize { width: 120.0, height: 38.0 };

    fn at(x: f32, y: f32) -> LogicalPoint {
        LogicalPoint { x, y }
    }

    #[test]
    fn a_plate_beside_the_pointer_flips_at_the_right_and_bottom_edges() {
        let open = beside(at(400.0, 300.0), 16.0, LABEL, SCREEN, 8.0);
        assert_eq!((open.origin, open.flipped_left, open.flipped_up), (at(416.0, 316.0), false, false));
        let right = beside(at(1200.0, 300.0), 16.0, LABEL, SCREEN, 8.0);
        assert_eq!((right.origin, right.flipped_left, right.flipped_up), (at(1064.0, 316.0), true, false));
        let bottom = beside(at(400.0, 700.0), 16.0, LABEL, SCREEN, 8.0);
        assert_eq!((bottom.origin, bottom.flipped_left, bottom.flipped_up), (at(416.0, 646.0), false, true));
        let corner = beside(at(1270.0, 715.0), 16.0, LABEL, SCREEN, 8.0);
        assert!(corner.flipped_left && corner.flipped_up, "both at the bottom-right corner");
        // The edge exactly: 1280 - 8 - 120 - 16 is the last place it fits.
        assert!(!beside(at(1136.0, 300.0), 16.0, LABEL, SCREEN, 8.0).flipped_left);
        assert!(beside(at(1137.0, 300.0), 16.0, LABEL, SCREEN, 8.0).flipped_left);
    }

    #[test]
    fn a_plate_is_kept_inside_at_the_left_and_top_edges_too() {
        let flipped = beside(at(60.0, 20.0), 16.0, LABEL, LogicalRect { right: 150.0, bottom: 60.0, ..SCREEN }, 8.0);
        assert!(flipped.flipped_left && flipped.flipped_up, "a small screen flips it both ways");
        assert_eq!(kept_inside(flipped.origin, LABEL, SCREEN, 6.0), at(6.0, 6.0), "then the left and top edges hold it");
        assert_eq!(kept_inside(at(1250.0, 700.0), LABEL, SCREEN, 6.0), at(1154.0, 676.0), "the right and bottom too");
        assert_eq!(kept_inside(at(300.0, 200.0), LABEL, SCREEN, 6.0), at(300.0, 200.0), "inside, it stays");
        let second = LogicalRect { left: 1280.0, right: 2560.0, ..SCREEN };
        assert_eq!(kept_inside(at(1200.0, 10.0), LABEL, second, 6.0), at(1286.0, 10.0), "a screen that starts further on");
    }

    #[test]
    fn a_box_label_sits_over_its_corner_or_inside_it_at_the_top_edge() {
        let framed = LogicalRect { left: 100.0, top: 200.0, right: 300.0, bottom: 280.0 };
        assert_eq!(over_corner(framed, LABEL, 6.0, SCREEN), at(100.0, 156.0));
        let at_top = LogicalRect { top: 10.0, bottom: 90.0, ..framed };
        assert_eq!(over_corner(at_top, LABEL, 6.0, SCREEN), at(106.0, 16.0));
    }

    #[test]
    fn the_bar_centres_on_the_work_area_below_its_top() {
        let work_area = LogicalRect { left: 0.0, top: 48.0, right: 1280.0, bottom: 720.0 };
        assert_eq!(centred_at_top(work_area, 400.0, 16.0), at(440.0, 64.0), "under a top bar");
    }
}
