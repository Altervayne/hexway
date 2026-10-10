//! The screen map's layout: the connected screens as Windows arranges them,
//! scaled by one factor into a box so screens of mixed scaling keep their
//! true relative sizes, centred, each inset so touching screens show a gap.
//! Only rectangles scale; whatever is drawn in them stays at its true size.
//! Pure: screens come in as physical desktop rectangles.

// -- Crate Imports --
use crate::config::{DockEdge, ScreenBox};
use crate::render::LogicalRect;

/// The inset of each screen inside its scaled rectangle.
const SCREEN_INSET: f32 = 4.0;
/// How near an edge, in DIPs, a point counts as on that edge.
pub(in crate::ui) const EDGE_REACH: f32 = 16.0;

/// Each screen's rectangle inside `area`, `padding` in from its sides, in
/// the order given, rounded to whole DIPs.
pub(in crate::ui) fn desktop_layout(
    screens: &[ScreenBox],
    area: LogicalRect,
    padding: f32,
) -> Vec<LogicalRect> {
    let (Some(left), Some(top), Some(right), Some(bottom)) = (
        screens.iter().map(|screen| screen.left).min(),
        screens.iter().map(|screen| screen.top).min(),
        screens.iter().map(|screen| screen.right).max(),
        screens.iter().map(|screen| screen.bottom).max(),
    ) else {
        return Vec::new();
    };
    let span_width = (right - left).max(1) as f32;
    let span_height = (bottom - top).max(1) as f32;
    let factor = ((area.width() - padding * 2.0) / span_width)
        .min((area.height() - padding * 2.0) / span_height)
        .max(0.0);
    let origin_left = area.left + (area.width() - span_width * factor) / 2.0;
    let origin_top = area.top + (area.height() - span_height * factor) / 2.0;
    screens
        .iter()
        .map(|screen| {
            let scaled = LogicalRect {
                left: origin_left + (screen.left - left) as f32 * factor,
                top: origin_top + (screen.top - top) as f32 * factor,
                right: origin_left + (screen.right - left) as f32 * factor,
                bottom: origin_top + (screen.bottom - top) as f32 * factor,
            };
            LogicalRect {
                left: (scaled.left + SCREEN_INSET).round(),
                top: (scaled.top + SCREEN_INSET).round(),
                right: (scaled.right - SCREEN_INSET).round(),
                bottom: (scaled.bottom - SCREEN_INSET).round(),
            }
        })
        .collect()
}

/// The strip along `edge` of `screen` a click moves the bar to: the side's
/// reach, short of the corners, where two sides meet.
pub(in crate::ui) fn edge_strip(screen: LogicalRect, edge: DockEdge) -> LogicalRect {
    let (reach, width, height) = (EDGE_REACH, screen.width(), screen.height());
    let across = |start: f32, end: f32| (start + reach.min(end - start), end - reach.min(end - start));
    match edge {
        DockEdge::Left | DockEdge::Right => {
            let (top, bottom) = across(screen.top, screen.bottom);
            let left = if edge == DockEdge::Left {
                screen.left
            } else {
                screen.right - reach.min(width)
            };
            LogicalRect {
                left,
                top,
                right: left + reach.min(width),
                bottom,
            }
        }
        DockEdge::Top | DockEdge::Bottom => {
            let (left, right) = across(screen.left, screen.right);
            let top = if edge == DockEdge::Top {
                screen.top
            } else {
                screen.bottom - reach.min(height)
            };
            LogicalRect {
                left,
                top,
                right,
                bottom: top + reach.min(height),
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{desktop_layout, edge_strip};
    use crate::config::{DockEdge, ScreenBox};
    use crate::render::LogicalRect;

    fn screen(left: i32, top: i32, right: i32, bottom: i32) -> ScreenBox {
        ScreenBox {
            left,
            top,
            right,
            bottom,
        }
    }

    const AREA: LogicalRect = LogicalRect {
        left: 0.0,
        top: 0.0,
        right: 600.0,
        bottom: 240.0,
    };

    #[test]
    fn mixed_scales_keep_their_true_relative_sizes_in_whole_dips() {
        let screens = [screen(0, 0, 3840, 2160), screen(3840, 0, 5760, 1080)];
        let rects = desktop_layout(&screens, AREA, 12.0);
        let (big, small) = (rects[0], rects[1]);
        let ratio = (big.width() + 8.0) / (small.width() + 8.0);
        assert!((ratio - 2.0).abs() < 0.05, "{ratio}");
        for rect in &rects {
            assert_eq!(rect.left, rect.left.round());
            assert!(rect.left >= 12.0 && rect.right <= 588.0);
            assert!(rect.top >= 12.0 && rect.bottom <= 228.0);
        }
        assert!(small.left - big.right >= 7.0, "touching screens show a gap");
    }

    #[test]
    fn an_edge_strip_runs_along_its_side_short_of_the_corners() {
        let rect = LogicalRect {
            left: 100.0,
            top: 50.0,
            right: 300.0,
            bottom: 170.0,
        };
        let strip = edge_strip(rect, DockEdge::Bottom);
        assert_eq!((strip.top, strip.bottom), (154.0, 170.0));
        assert_eq!((strip.left, strip.right), (116.0, 284.0));
        let side = edge_strip(rect, DockEdge::Left);
        assert_eq!((side.left, side.right, side.top, side.bottom), (100.0, 116.0, 66.0, 154.0));
    }
}
