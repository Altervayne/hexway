//! Screen placement for the bars and Start: a bar's docked rectangle per edge,
//! Start anchored to the Start button it opened from (or centred when no bar is
//! on the screen) and clamped into the work area, and the shadow window around
//! it. Pure geometry in physical screen pixels.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::platform::ScreenRectangle;
use crate::render::{DpiScale, LogicalRect, LogicalSize};

/// Start keeps this far from the work area's edges, except the side it sits
/// flush against.
const WORK_AREA_MARGIN: f32 = 8.0;
/// Start is never taller than the work area minus this.
const HEIGHT_ALLOWANCE: f32 = 16.0;
/// The shadow's reach around the panel: left and right, top, bottom.
const SHADOW_SIDE: f32 = 32.0;
const SHADOW_TOP: f32 = 20.0;
const SHADOW_BOTTOM: f32 = 44.0;

// ###################
// # Start placement #
// ###################

/// Start's size on a work area: the compact size, shortened to fit.
pub(super) fn start_size(size: LogicalSize, work_area: ScreenRectangle, dpi: u32) -> LogicalSize {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let available = scale.physical_to_logical(work_area.height()) - HEIGHT_ALLOWANCE;
    LogicalSize {
        width: size.width,
        height: (size.height.min(available) / 4.0).floor() * 4.0,
    }
}

/// Place Start against the Start button's bar-local `anchor`: on the side away
/// from the bar's edge, its leading edge on the button's, clamped into the
/// work area.
pub(super) fn start_placement(
    anchor: LogicalRect,
    bar_screen_bounds: ScreenRectangle,
    dpi: u32,
    edge: DockEdge,
    size: LogicalSize,
    work_area: ScreenRectangle,
) -> ScreenRectangle {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let button_left = bar_screen_bounds.left + scale.logical_to_physical(anchor.left);
    let button_top = bar_screen_bounds.top + scale.logical_to_physical(anchor.top);
    let button_right = bar_screen_bounds.left + scale.logical_to_physical(anchor.right);
    let button_bottom = bar_screen_bounds.top + scale.logical_to_physical(anchor.bottom);
    let width = scale.logical_to_physical(size.width);
    let height = scale.logical_to_physical(size.height);
    let (left, top) = match edge {
        DockEdge::Bottom => (button_left, button_top - height),
        DockEdge::Top => (button_left, button_bottom),
        DockEdge::Left => (button_right, button_top),
        DockEdge::Right => (button_left - width, button_top),
    };
    let unclamped = ScreenRectangle {
        left,
        top,
        right: left + width,
        bottom: top + height,
    };
    clamp_rectangle_into(unclamped, inset_except(work_area, Some(edge), scale))
}

/// Centre Start on a screen with no bar: centred across, a third down.
pub(super) fn centred_start_placement(
    size: LogicalSize,
    work_area: ScreenRectangle,
    dpi: u32,
) -> ScreenRectangle {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let width = scale.logical_to_physical(size.width);
    let height = scale.logical_to_physical(size.height);
    let left = work_area.left + (work_area.width() - width) / 2;
    let top = work_area.top + (work_area.height() - height) / 3;
    let placed = ScreenRectangle {
        left,
        top,
        right: left + width,
        bottom: top + height,
    };
    clamp_rectangle_into(placed, inset_except(work_area, None, scale))
}

/// The shadow window around Start: the panel plus the shadow's reach, cut to
/// the work area so it never darkens a docked bar.
pub(super) fn shadow_placement(
    start: ScreenRectangle,
    work_area: ScreenRectangle,
    dpi: u32,
) -> ScreenRectangle {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let side = scale.logical_to_physical(SHADOW_SIDE);
    ScreenRectangle {
        left: (start.left - side).max(work_area.left),
        top: (start.top - scale.logical_to_physical(SHADOW_TOP)).max(work_area.top),
        right: (start.right + side).min(work_area.right),
        bottom: (start.bottom + scale.logical_to_physical(SHADOW_BOTTOM)).min(work_area.bottom),
    }
}

/// The work area pulled in by the margin on every side but `flush`.
fn inset_except(
    work_area: ScreenRectangle,
    flush: Option<DockEdge>,
    scale: DpiScale,
) -> ScreenRectangle {
    let margin = scale.logical_to_physical(WORK_AREA_MARGIN);
    let inset = |side: DockEdge| if flush == Some(side) { 0 } else { margin };
    ScreenRectangle {
        left: work_area.left + inset(DockEdge::Left),
        top: work_area.top + inset(DockEdge::Top),
        right: work_area.right - inset(DockEdge::Right),
        bottom: work_area.bottom - inset(DockEdge::Bottom),
    }
}

/// Shift `rectangle` so it sits within `bounds`, preserving its size. If it is
/// larger than `bounds` on an axis, its start edge pins to the bounds' start.
fn clamp_rectangle_into(rectangle: ScreenRectangle, bounds: ScreenRectangle) -> ScreenRectangle {
    let width = rectangle.width();
    let height = rectangle.height();
    let left = rectangle.left.min(bounds.right - width).max(bounds.left);
    let top = rectangle.top.min(bounds.bottom - height).max(bounds.top);
    ScreenRectangle {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

// ####################
// # Docked placement #
// ####################

/// Compute the docked bar rectangle from a monitor's bounds, the edge, and the
/// physical thickness.
pub(super) fn docked_placement(
    bounds: ScreenRectangle,
    edge: DockEdge,
    thickness: i32,
) -> ScreenRectangle {
    match edge {
        DockEdge::Top => ScreenRectangle {
            left: bounds.left,
            top: bounds.top,
            right: bounds.right,
            bottom: bounds.top + thickness,
        },
        DockEdge::Bottom => ScreenRectangle {
            left: bounds.left,
            top: bounds.bottom - thickness,
            right: bounds.right,
            bottom: bounds.bottom,
        },
        DockEdge::Left => ScreenRectangle {
            left: bounds.left,
            top: bounds.top,
            right: bounds.left + thickness,
            bottom: bounds.bottom,
        },
        DockEdge::Right => ScreenRectangle {
            left: bounds.right - thickness,
            top: bounds.top,
            right: bounds.right,
            bottom: bounds.bottom,
        },
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{centred_start_placement, shadow_placement, start_placement, start_size};
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;
    use crate::render::{LogicalRect, LogicalSize};

    const WORK_AREA: ScreenRectangle = ScreenRectangle {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1032,
    };
    const SIZE: LogicalSize = LogicalSize {
        width: 600.0,
        height: 628.0,
    };

    #[test]
    fn start_sits_flush_on_a_bottom_bar_at_its_button() {
        let bar = ScreenRectangle {
            left: 0,
            top: 1032,
            right: 1920,
            bottom: 1080,
        };
        let anchor = LogicalRect {
            left: 4.0,
            top: 0.0,
            right: 52.0,
            bottom: 48.0,
        };
        let placed = start_placement(anchor, bar, 96, DockEdge::Bottom, SIZE, WORK_AREA);
        assert_eq!((placed.left, placed.bottom), (8, 1032));
        assert_eq!((placed.width(), placed.height()), (600, 628));
    }

    #[test]
    fn a_short_work_area_shortens_start_and_a_lone_screen_centres_it() {
        let short = ScreenRectangle {
            bottom: 500,
            ..WORK_AREA
        };
        assert_eq!(start_size(SIZE, short, 96).height, 484.0);
        let centred = centred_start_placement(SIZE, WORK_AREA, 96);
        assert_eq!(centred.left, 660);
        assert_eq!(centred.top, 134);
    }

    #[test]
    fn the_shadow_never_reaches_past_the_work_area() {
        let start = ScreenRectangle {
            left: 8,
            top: 404,
            right: 608,
            bottom: 1032,
        };
        let shadow = shadow_placement(start, WORK_AREA, 96);
        assert_eq!(
            shadow,
            ScreenRectangle {
                left: 0,
                top: 384,
                right: 640,
                bottom: 1032
            }
        );
    }
}
