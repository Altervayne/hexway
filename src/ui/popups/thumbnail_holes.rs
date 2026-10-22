//! The holes live thumbnails leave in what Hexway paints. DWM composes a
//! thumbnail outside our drawing, so nothing of ours goes over or under its
//! rectangle: a fill around one is laid as bands that cover the rest of its
//! area and never a hole.

// -- Crate Imports --
use crate::render::LogicalRect;

/// The parts of `outer` outside every hole, as horizontal slabs cut at each
/// hole's top and bottom, then split around the holes each slab crosses.
pub(super) fn bands_outside(outer: LogicalRect, holes: &[LogicalRect]) -> Vec<LogicalRect> {
    let holes: Vec<LogicalRect> = holes.iter().filter_map(|hole| common(outer, *hole)).collect();
    let mut cuts: Vec<f32> = [outer.top, outer.bottom]
        .into_iter()
        .chain(holes.iter().flat_map(|hole| [hole.top, hole.bottom]))
        .collect();
    cuts.sort_by(f32::total_cmp);
    cuts.dedup();
    let mut bands = Vec::new();
    for slab in cuts.windows(2) {
        let (top, bottom) = (slab[0], slab[1]);
        let mut crossing: Vec<(f32, f32)> = holes
            .iter()
            .filter(|hole| hole.top < bottom && top < hole.bottom)
            .map(|hole| (hole.left, hole.right))
            .collect();
        crossing.sort_by(|one, other| one.0.total_cmp(&other.0));
        let mut left = outer.left;
        for (start, end) in crossing.into_iter().chain([(outer.right, outer.right)]) {
            if start > left {
                bands.push(LogicalRect { left, top, right: start, bottom });
            }
            left = left.max(end);
        }
    }
    bands
}

/// Whether two rectangles share any area.
pub(super) fn overlaps(one: LogicalRect, other: LogicalRect) -> bool {
    common(one, other).is_some()
}

/// The area two rectangles share, if any.
fn common(one: LogicalRect, other: LogicalRect) -> Option<LogicalRect> {
    let shared = LogicalRect {
        left: one.left.max(other.left),
        top: one.top.max(other.top),
        right: one.right.min(other.right),
        bottom: one.bottom.min(other.bottom),
    };
    (shared.width() > 0.0 && shared.height() > 0.0).then_some(shared)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{bands_outside, overlaps};
    use crate::render::LogicalRect;

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> LogicalRect {
        LogicalRect { left, top, right, bottom }
    }

    fn area(rects: &[LogicalRect]) -> f32 {
        rects.iter().map(|rect| rect.width() * rect.height()).sum()
    }

    fn assert_clear(bands: &[LogicalRect], holes: &[LogicalRect]) {
        for band in bands {
            assert!(band.width() > 0.0 && band.height() > 0.0, "{band:?}");
            for hole in holes {
                assert!(!overlaps(*band, *hole), "{band:?} over {hole:?}");
            }
        }
        for (index, band) in bands.iter().enumerate() {
            for other in &bands[index + 1..] {
                assert!(!overlaps(*band, *other), "{band:?} and {other:?}");
            }
        }
    }

    #[test]
    fn the_bands_cover_the_well_and_never_the_hole() {
        let well = rect(0.0, 0.0, 208.0, 128.0);
        let hole = rect(10.0, 2.0, 198.0, 126.0);
        let bands = bands_outside(well, &[hole]);
        assert_eq!(area(&bands), 208.0 * 128.0 - hole.width() * hole.height());
        assert_eq!(bands.len(), 4);
        assert_clear(&bands, &[hole]);
    }

    #[test]
    fn several_holes_side_by_side_and_one_past_the_edge_leave_the_rest_whole() {
        let screen = rect(0.0, 0.0, 120.0, 80.0);
        let holes = [rect(4.0, 4.0, 56.0, 40.0), rect(64.0, 10.0, 116.0, 76.0), rect(100.0, -8.0, 140.0, 4.0)];
        let bands = bands_outside(screen, &holes);
        let inside = 52.0 * 36.0 + 52.0 * 66.0 + 20.0 * 4.0;
        assert_eq!(area(&bands), 120.0 * 80.0 - inside);
        assert_clear(&bands, &holes);
        assert_eq!(bands_outside(screen, &[]), [screen], "no hole leaves one band");
        assert_eq!(bands_outside(screen, &[rect(200.0, 0.0, 240.0, 40.0)]), [screen]);
    }

    #[test]
    fn overlapping_holes_are_left_out_once() {
        let screen = rect(0.0, 0.0, 100.0, 100.0);
        let holes = [rect(10.0, 10.0, 60.0, 60.0), rect(40.0, 40.0, 90.0, 90.0)];
        let bands = bands_outside(screen, &holes);
        assert_eq!(area(&bands), 100.0 * 100.0 - (2.0 * 50.0 * 50.0 - 20.0 * 20.0));
        assert_clear(&bands, &holes);
    }

    #[test]
    fn a_hole_inside_a_wider_one_leaves_the_wide_hole_clear() {
        let screen = rect(0.0, 0.0, 100.0, 100.0);
        let holes = [rect(10.0, 10.0, 90.0, 90.0), rect(20.0, 20.0, 30.0, 30.0)];
        let bands = bands_outside(screen, &holes);
        assert_eq!(area(&bands), 100.0 * 100.0 - 80.0 * 80.0);
        assert_clear(&bands, &holes);
    }
}
