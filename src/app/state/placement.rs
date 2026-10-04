//! Screen placement for the bars and the command hub: a bar's docked rectangle
//! per edge, and the hub popup anchored to its toggle button and clamped into the
//! monitor's work area. Pure geometry in physical screen pixels.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::platform::ScreenRectangle;
use crate::render::{DpiScale, LogicalRect};

// ===================
//  The command hub's fixed size in logical pixels (DIPs), converted to physical
//  pixels per monitor at open time. A comfortable palette: wide enough for
//  labels, tall enough for a useful run of rows before scrolling.
// ===================
pub(super) const HUB_WIDTH_LOGICAL: f32 = 360.0;
pub(super) const HUB_HEIGHT_LOGICAL: f32 = 420.0;

// #################
// # Hub placement #
// #################

/// Compute the hub's screen placement from the Start button's bar-local anchor.
/// The anchor (DIPs) is scaled to physical pixels and offset by the bar's client
/// screen origin — a borderless popup's window origin is its client origin — then
/// the hub is placed against the button on the side away from the docked edge, and
/// clamped into the monitor's work area so it never opens off-screen.
pub(super) fn hub_placement(
    anchor: LogicalRect,
    bar_screen_bounds: ScreenRectangle,
    dpi: u32,
    edge: DockEdge,
    work_area: ScreenRectangle,
) -> ScreenRectangle {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let button_left = bar_screen_bounds.left + scale.logical_to_physical(anchor.left);
    let button_top = bar_screen_bounds.top + scale.logical_to_physical(anchor.top);
    let button_right = bar_screen_bounds.left + scale.logical_to_physical(anchor.right);
    let button_bottom = bar_screen_bounds.top + scale.logical_to_physical(anchor.bottom);

    let hub_width = scale.logical_to_physical(HUB_WIDTH_LOGICAL);
    let hub_height = scale.logical_to_physical(HUB_HEIGHT_LOGICAL);

    // Open into the screen, away from the edge the bar is docked to.
    let unclamped = match edge {
        DockEdge::Bottom => ScreenRectangle {
            left: button_left,
            top: button_top - hub_height,
            right: button_left + hub_width,
            bottom: button_top,
        },
        DockEdge::Top => ScreenRectangle {
            left: button_left,
            top: button_bottom,
            right: button_left + hub_width,
            bottom: button_bottom + hub_height,
        },
        DockEdge::Left => ScreenRectangle {
            left: button_right,
            top: button_top,
            right: button_right + hub_width,
            bottom: button_top + hub_height,
        },
        DockEdge::Right => ScreenRectangle {
            left: button_left - hub_width,
            top: button_top,
            right: button_left,
            bottom: button_top + hub_height,
        },
    };
    clamp_rectangle_into(unclamped, work_area)
}

/// Shift `rectangle` so it sits within `bounds`, preserving its size. If it is
/// larger than `bounds` on an axis, its start edge pins to the bounds' start.
fn clamp_rectangle_into(rectangle: ScreenRectangle, bounds: ScreenRectangle) -> ScreenRectangle {
    let width = rectangle.width();
    let height = rectangle.height();

    let mut left = rectangle.left;
    if left + width > bounds.right {
        left = bounds.right - width;
    }
    if left < bounds.left {
        left = bounds.left;
    }

    let mut top = rectangle.top;
    if top + height > bounds.bottom {
        top = bounds.bottom - height;
    }
    if top < bounds.top {
        top = bounds.top;
    }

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
