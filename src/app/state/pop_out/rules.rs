//! The rules a popped-out bar follows, pure: the outermost row that takes the
//! pointer while it hides, how near them a point is, the caption corner where
//! a rest takes longer, which way the bar slides,
//! and which parts take the pointer while it shows or hides, and the band it
//! spans: along its edge only what the other appbars leave, as a docked bar
//! gets. Sizes come in as physical pixels or DIPs as named, so every rule is
//! tested without a window.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::platform::{PhysicalPoint, ScreenRectangle};
use crate::render::{DpiScale, LogicalPoint, LogicalRect};

/// The rows of the screen edge that take the pointer while the bar hides,
/// in device pixels.
pub(super) const TRIGGER_ROWS: i32 = 2;
/// The caption corner's length along a top bar and down a right one, in DIPs.
const TOP_CORNER: f32 = 140.0;
const RIGHT_CORNER: f32 = 48.0;
/// How far past its own thickness a bar slides, so an island's shadow
/// leaves with it.
const SLIDE_PAST: f32 = 12.0;

/// The band of a popped-out bar on `edge` of `monitor`: its length kept to
/// the work area's, so it never runs under another appbar such as Explorer's
/// taskbar on a side the bar is not on, and its thickness on the screen's
/// edge, since it reserves nothing. The work area can only shrink the length:
/// the bar's own reservation, when it had one, lies across it, never along.
/// A work area off `monitor` (read before the bar moved) is not used.
pub(in crate::app::state) fn pop_band(
    band: ScreenRectangle,
    edge: DockEdge,
    monitor: ScreenRectangle,
    work_area: Option<ScreenRectangle>,
) -> ScreenRectangle {
    let inside = |work: &ScreenRectangle| {
        work.left >= monitor.left && work.top >= monitor.top && work.right <= monitor.right && work.bottom <= monitor.bottom
    };
    let Some(work) = work_area.filter(inside) else {
        return band;
    };
    let clamped = match edge {
        DockEdge::Left | DockEdge::Right => ScreenRectangle {
            top: band.top.max(work.top),
            bottom: band.bottom.min(work.bottom),
            ..band
        },
        DockEdge::Top | DockEdge::Bottom => ScreenRectangle {
            left: band.left.max(work.left),
            right: band.right.min(work.right),
            ..band
        },
    };
    if clamped.width() > 0 && clamped.height() > 0 { clamped } else { band }
}

/// The outermost rows of a bar window `size` wide and high on `edge`, in
/// window pixels: what takes the pointer while it hides.
pub(super) fn trigger_row(edge: DockEdge, (width, height): (i32, i32)) -> ScreenRectangle {
    let rows = TRIGGER_ROWS.min(width).min(height);
    match edge {
        DockEdge::Bottom => ScreenRectangle {
            left: 0,
            top: height - rows,
            right: width,
            bottom: height,
        },
        DockEdge::Top => ScreenRectangle {
            left: 0,
            top: 0,
            right: width,
            bottom: rows,
        },
        DockEdge::Left => ScreenRectangle {
            left: 0,
            top: 0,
            right: rows,
            bottom: height,
        },
        DockEdge::Right => ScreenRectangle {
            left: width - rows,
            top: 0,
            right: width,
            bottom: height,
        },
    }
}

/// Whether `point`, in the bar's DIPs, is in a caption corner: the right end
/// of a top bar, the top end of a right one. Bars `length` DIPs long.
pub(super) fn in_caption_corner(edge: DockEdge, point: LogicalPoint, length: f32) -> bool {
    match edge {
        DockEdge::Top => point.x >= length - TOP_CORNER,
        DockEdge::Right => point.y < RIGHT_CORNER,
        DockEdge::Bottom | DockEdge::Left => false,
    }
}

/// Whether `point` is on one of `rows` or within `reach` of it, all in the
/// same pixels.
pub(super) fn near_rows(rows: &[ScreenRectangle], point: PhysicalPoint, reach: i32) -> bool {
    rows.iter().any(|row| {
        let along = point.x >= row.left - reach && point.x < row.right + reach;
        along && point.y >= row.top - reach && point.y < row.bottom + reach
    })
}

/// Which of `spans`, each a start and an end in DIPs, is nearest to `along`.
pub(super) fn nearest_span(spans: impl IntoIterator<Item = (usize, (f32, f32))>, along: f32) -> Option<usize> {
    let off = |(start, end): (f32, f32)| (start - along).max(along - end).max(0.0);
    spans.into_iter().min_by(|one, other| off(one.1).total_cmp(&off(other.1))).map(|(which, _)| which)
}

/// Where a bar `thickness` DIPs thick on `edge` slides to as it hides, and
/// from as it shows: past its own edge.
pub(super) fn slide_offset(edge: DockEdge, thickness: f32) -> LogicalPoint {
    let distance = thickness + SLIDE_PAST;
    match edge {
        DockEdge::Bottom => LogicalPoint { x: 0.0, y: distance },
        DockEdge::Top => LogicalPoint { x: 0.0, y: -distance },
        DockEdge::Left => LogicalPoint { x: -distance, y: 0.0 },
        DockEdge::Right => LogicalPoint { x: distance, y: 0.0 },
    }
}

/// Each island of a bar on `edge` stretched to the screen edge, so a fling
/// to the edge still lands on it: what takes the pointer while it shows.
fn islands_to_edge(
    edge: DockEdge,
    islands: &[LogicalRect],
    (width, height): (f32, f32),
) -> Vec<LogicalRect> {
    islands
        .iter()
        .map(|island| match edge {
            DockEdge::Bottom => LogicalRect {
                bottom: height,
                ..*island
            },
            DockEdge::Top => LogicalRect {
                top: 0.0,
                ..*island
            },
            DockEdge::Left => LogicalRect {
                left: 0.0,
                ..*island
            },
            DockEdge::Right => LogicalRect {
                right: width,
                ..*island
            },
        })
        .collect()
}

/// What `islands`, in DIPs, take of the pointer on a bar window `size` wide
/// and high at `scale` on `edge`, in window pixels: each stretched to the
/// screen edge, never past itself toward the work area.
pub(in crate::app::state) fn region_to_edge(
    edge: DockEdge,
    islands: &[LogicalRect],
    size: (i32, i32),
    scale: DpiScale,
) -> Vec<ScreenRectangle> {
    let logical = (scale.physical_to_logical(size.0), scale.physical_to_logical(size.1));
    islands_to_edge(edge, islands, logical)
        .into_iter()
        .map(|rect| ScreenRectangle {
            left: scale.logical_to_physical(rect.left),
            top: scale.logical_to_physical(rect.top),
            right: scale.logical_to_physical(rect.right),
            bottom: scale.logical_to_physical(rect.bottom),
        })
        .collect()
}

/// The outermost rows under one island's stretch, `start` to `end` along a
/// bar window `size` wide and high on `edge`, in window pixels.
pub(super) fn trigger_span(
    edge: DockEdge,
    size: (i32, i32),
    (start, end): (i32, i32),
) -> ScreenRectangle {
    let row = trigger_row(edge, size);
    if edge.is_horizontal() {
        ScreenRectangle {
            left: start,
            right: end,
            ..row
        }
    } else {
        ScreenRectangle {
            top: start,
            bottom: end,
            ..row
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        in_caption_corner, islands_to_edge, nearest_span, slide_offset, trigger_row, trigger_span,
    };
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;
    use crate::render::{LogicalPoint, LogicalRect};

    #[test]
    fn the_trigger_is_the_outermost_two_rows_on_every_edge() {
        let row = |edge| trigger_row(edge, (1920, 72));
        assert_eq!(
            row(DockEdge::Bottom),
            ScreenRectangle {
                left: 0,
                top: 70,
                right: 1920,
                bottom: 72
            }
        );
        assert_eq!(row(DockEdge::Top).bottom, 2);
        assert_eq!(trigger_row(DockEdge::Right, (84, 1080)).left, 82);
        assert_eq!(trigger_row(DockEdge::Left, (84, 1080)).right, 2);
    }

    #[test]
    fn only_the_caption_corners_rest_longer() {
        let point = |x, y| LogicalPoint { x, y };
        assert!(in_caption_corner(DockEdge::Top, point(1800.0, 1.0), 1920.0));
        assert!(!in_caption_corner(DockEdge::Top, point(100.0, 1.0), 1920.0));
        assert!(in_caption_corner(DockEdge::Right, point(1.0, 20.0), 1080.0));
        assert!(!in_caption_corner(DockEdge::Bottom, point(1900.0, 1.0), 1920.0));
        assert!(!in_caption_corner(DockEdge::Left, point(1.0, 20.0), 1080.0));
    }

    #[test]
    fn a_rest_beside_an_island_is_the_nearest_one_s() {
        let spans = [(0, (10.0, 120.0)), (2, (128.0, 300.0))];
        for (along, island) in [(4.0, 0), (60.0, 0), (123.0, 0), (126.0, 2), (200.0, 2), (308.0, 2)] {
            assert_eq!(nearest_span(spans, along), Some(island), "{along}");
        }
        assert_eq!(nearest_span([], 60.0), None, "none hides any more");
    }

    #[test]
    fn a_bar_slides_past_its_own_edge_and_islands_reach_the_screen_edge() {
        assert_eq!(slide_offset(DockEdge::Bottom, 48.0), LogicalPoint { x: 0.0, y: 60.0 });
        assert_eq!(slide_offset(DockEdge::Left, 56.0), LogicalPoint { x: -68.0, y: 0.0 });
        let island = LogicalRect {
            left: 8.0,
            top: 6.0,
            right: 120.0,
            bottom: 42.0,
        };
        let reached = islands_to_edge(DockEdge::Bottom, &[island], (1920.0, 48.0));
        assert_eq!(reached[0].bottom, 48.0);
        assert_eq!(reached[0].top, 6.0);
        let side = LogicalRect {
            left: 6.0,
            top: 8.0,
            right: 50.0,
            bottom: 120.0,
        };
        assert_eq!(islands_to_edge(DockEdge::Right, &[side], (56.0, 1080.0))[0].right, 56.0);
        assert_eq!(islands_to_edge(DockEdge::Left, &[side], (56.0, 1080.0))[0].left, 0.0);
        assert_eq!(islands_to_edge(DockEdge::Top, &[island], (1920.0, 48.0))[0].top, 0.0);
    }

    #[test]
    fn a_hidden_islands_trigger_runs_under_its_own_stretch_only() {
        let span = trigger_span(DockEdge::Bottom, (1920, 72), (10, 120));
        assert_eq!((span.left, span.top, span.right, span.bottom), (10, 70, 120, 72));
        let span = trigger_span(DockEdge::Right, (84, 1080), (900, 1070));
        assert_eq!((span.left, span.top, span.right, span.bottom), (82, 900, 84, 1070));
    }

    #[test]
    fn a_popped_out_side_bar_stops_where_the_taskbar_starts() {
        use super::pop_band;
        let monitor = ScreenRectangle { left: 1920, top: -45, right: 3840, bottom: 1035 };
        let band = ScreenRectangle { left: 3784, ..monitor };
        // Explorer's taskbar holds the bottom 48 px; another bar the left 56.
        let work = ScreenRectangle { left: 1976, top: -45, right: 3840, bottom: 987 };
        let placed = pop_band(band, DockEdge::Right, monitor, Some(work));
        assert_eq!(placed, ScreenRectangle { bottom: 987, ..band }, "the length stops at the taskbar");
        assert_eq!((placed.left, placed.right), (3784, 3840), "the thickness stays on the edge");
        let bottom = ScreenRectangle { top: 987, ..monitor };
        let across = pop_band(bottom, DockEdge::Bottom, monitor, Some(work));
        assert_eq!((across.left, across.right, across.top, across.bottom), (1976, 3840, 987, 1035));
        let elsewhere = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1032 };
        assert_eq!(pop_band(band, DockEdge::Right, monitor, Some(elsewhere)), band, "another screen's area");
        assert_eq!(pop_band(band, DockEdge::Right, monitor, None), band);
    }
}
