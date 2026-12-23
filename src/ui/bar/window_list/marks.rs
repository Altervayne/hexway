//! Where a window button's marks sit, in the bar's own terms so one rule
//! serves all four edges: the indicator lane is 3 DIP thick, 2 in from the
//! plate's screen-edge side; the attention pip sits in the far-side corner at
//! the start of the bar, 3 in; the icon is centred, moved toward the far side
//! just enough never to cross the lane. Mark lengths are whole device pixels
//! and centred on the device grid, so every button draws them alike.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::render::{DpiScale, LogicalRect};

/// The lane's distance from the plate's screen-edge side, and its thickness.
pub(in crate::ui::bar) const LANE_INSET: f32 = 2.0;
pub(super) const LANE_THICKNESS: f32 = 3.0;
/// The pip's box and its inset from the corner.
const PIP_WIDTH: f32 = 10.0;
const PIP_HEIGHT: f32 = 9.0;
const PIP_INSET: f32 = 3.0;
/// The active line's length.
const ACTIVE_LINE_LENGTH: f32 = 18.0;

/// A length rounded to whole device pixels, at least one.
pub(in crate::ui::bar) fn device_length(length: f32, scale: DpiScale) -> f32 {
    let pixel = scale.device_pixel();
    ((length / pixel).round().max(1.0)) * pixel
}

/// A rect `length` long along the bar and `thickness` across it, centred on
/// the plate along the bar, `inset` in from the plate's screen-edge side.
pub(in crate::ui::bar) fn lane_rect(
    plate: LogicalRect,
    edge: DockEdge,
    center_main: f32,
    length: f32,
    inset: f32,
    thickness: f32,
) -> LogicalRect {
    let start = center_main - length / 2.0;
    match edge {
        DockEdge::Bottom => LogicalRect {
            left: start,
            right: start + length,
            top: plate.bottom - inset - thickness,
            bottom: plate.bottom - inset,
        },
        DockEdge::Top => LogicalRect {
            left: start,
            right: start + length,
            top: plate.top + inset,
            bottom: plate.top + inset + thickness,
        },
        DockEdge::Left => LogicalRect {
            top: start,
            bottom: start + length,
            left: plate.left + inset,
            right: plate.left + inset + thickness,
        },
        DockEdge::Right => LogicalRect {
            top: start,
            bottom: start + length,
            left: plate.right - inset - thickness,
            right: plate.right - inset,
        },
    }
}

/// The plate's centre along the bar, on the device grid.
pub(in crate::ui::bar) fn main_center(plate: LogicalRect, edge: DockEdge, scale: DpiScale) -> f32 {
    let center = if edge.is_horizontal() {
        (plate.left + plate.right) / 2.0
    } else {
        (plate.top + plate.bottom) / 2.0
    };
    scale.snap(center)
}

/// The running marks: one per window up to three, or one longer mark for a
/// single window or a launch in flight.
pub(in crate::ui::bar) fn indicator_rects(
    plate: LogicalRect,
    edge: DockEdge,
    windows: usize,
    scale: DpiScale,
) -> Vec<LogicalRect> {
    let center = main_center(plate, edge, scale);
    let gap = device_length(2.0, scale);
    let thickness = device_length(LANE_THICKNESS, scale);
    let lengths: &[f32] = match windows {
        0 | 1 => &[6.0],
        2 => &[4.0, 4.0],
        _ => &[4.0, 4.0, 4.0],
    };
    let lengths: Vec<f32> = lengths
        .iter()
        .map(|length| device_length(*length, scale))
        .collect();
    let total = lengths.iter().sum::<f32>() + gap * (lengths.len() - 1) as f32;
    let mut cursor = center - total / 2.0;
    lengths
        .iter()
        .map(|length| {
            let rect = lane_rect(
                plate,
                edge,
                cursor + length / 2.0,
                *length,
                LANE_INSET,
                thickness,
            );
            cursor += length + gap;
            rect
        })
        .collect()
}

/// A hive's member segments in the lane: `count` of them, 4 long and 2
/// apart, centred on the plate.
pub(in crate::ui::bar) fn segment_rects(
    plate: LogicalRect,
    edge: DockEdge,
    count: usize,
    scale: DpiScale,
) -> Vec<LogicalRect> {
    let center = main_center(plate, edge, scale);
    let gap = device_length(2.0, scale);
    let length = device_length(4.0, scale);
    let thickness = device_length(LANE_THICKNESS, scale);
    let total = length * count as f32 + gap * count.saturating_sub(1) as f32;
    let start = center - total / 2.0;
    (0..count)
        .map(|index| {
            let middle = start + index as f32 * (length + gap) + length / 2.0;
            lane_rect(plate, edge, middle, length, LANE_INSET, thickness)
        })
        .collect()
}

/// The active line in the lane.
pub(in crate::ui::bar) fn active_line_rect(
    plate: LogicalRect,
    edge: DockEdge,
    scale: DpiScale,
) -> LogicalRect {
    lane_rect(
        plate,
        edge,
        main_center(plate, edge, scale),
        device_length(ACTIVE_LINE_LENGTH, scale),
        LANE_INSET,
        device_length(LANE_THICKNESS, scale),
    )
}

/// The attention pip: the far-side corner at the start of the bar.
pub(in crate::ui::bar) fn pip_rect(plate: LogicalRect, edge: DockEdge) -> LogicalRect {
    let (left, top) = match edge {
        DockEdge::Bottom => (plate.left + PIP_INSET, plate.top + PIP_INSET),
        DockEdge::Top => (
            plate.left + PIP_INSET,
            plate.bottom - PIP_INSET - PIP_HEIGHT,
        ),
        DockEdge::Left => (plate.right - PIP_INSET - PIP_WIDTH, plate.top + PIP_INSET),
        DockEdge::Right => (plate.left + PIP_INSET, plate.top + PIP_INSET),
    };
    LogicalRect {
        left,
        top,
        right: left + PIP_WIDTH,
        bottom: top + PIP_HEIGHT,
    }
}

/// A window button's icon box: 24 DIP on plates whose cross is 32 or more,
/// 20 from 28, 16 below; 8 in from the start on a labelled button, else
/// centred.
pub(in crate::ui::bar) fn slot_icon_rect(plate: LogicalRect, edge: DockEdge, labelled: bool) -> LogicalRect {
    let cross = if edge.is_horizontal() {
        plate.height()
    } else {
        plate.width()
    };
    let side = if cross >= 32.0 {
        24.0
    } else if cross >= 28.0 {
        20.0
    } else {
        16.0
    };
    if !labelled {
        return icon_rect(plate, edge, side);
    }
    let square = LogicalRect {
        right: plate.left + plate.height(),
        ..plate
    };
    let centred = icon_rect(square, edge, side);
    let left = plate.left + 8.0;
    LogicalRect {
        left,
        right: left + side,
        ..centred
    }
}

/// The icon box of `side` in `plate`: centred, then moved toward the far side
/// until it clears the lane.
pub(in crate::ui::bar) fn icon_rect(plate: LogicalRect, edge: DockEdge, side: f32) -> LogicalRect {
    let lane = LANE_INSET + LANE_THICKNESS;
    let center_x = (plate.left + plate.right) / 2.0;
    let center_y = (plate.top + plate.bottom) / 2.0;
    let mut rect = LogicalRect {
        left: center_x - side / 2.0,
        top: center_y - side / 2.0,
        right: center_x + side / 2.0,
        bottom: center_y + side / 2.0,
    };
    let shift = match edge {
        DockEdge::Bottom => (rect.bottom - (plate.bottom - lane)).max(0.0),
        DockEdge::Top => ((plate.top + lane) - rect.top).max(0.0),
        DockEdge::Left => ((plate.left + lane) - rect.left).max(0.0),
        DockEdge::Right => (rect.right - (plate.right - lane)).max(0.0),
    };
    match edge {
        DockEdge::Bottom => {
            rect.top -= shift;
            rect.bottom -= shift;
        }
        DockEdge::Top => {
            rect.top += shift;
            rect.bottom += shift;
        }
        DockEdge::Left => {
            rect.left += shift;
            rect.right += shift;
        }
        DockEdge::Right => {
            rect.left -= shift;
            rect.right -= shift;
        }
    }
    rect
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{icon_rect, indicator_rects, pip_rect};
    use crate::config::DockEdge;
    use crate::render::{DpiScale, LogicalRect};

    const EDGES: [DockEdge; 4] = [
        DockEdge::Bottom,
        DockEdge::Top,
        DockEdge::Left,
        DockEdge::Right,
    ];

    fn plate(side: f32) -> LogicalRect {
        LogicalRect {
            left: 100.0,
            top: 4.0,
            right: 100.0 + side,
            bottom: 4.0 + side,
        }
    }

    fn overlaps(first: LogicalRect, second: LogicalRect) -> bool {
        first.left < second.right
            && second.left < first.right
            && first.top < second.bottom
            && second.top < first.bottom
    }

    #[test]
    fn the_icon_never_crosses_the_lane_and_moves_one_dip_on_small_plates() {
        for edge in EDGES {
            for (side, icon) in [(40.0, 24.0), (32.0, 24.0), (28.0, 20.0), (24.0, 16.0)] {
                let box_rect = icon_rect(plate(side), edge, icon);
                for mark in indicator_rects(plate(side), edge, 3, DpiScale::from_dots_per_inch(96))
                {
                    assert!(!overlaps(box_rect, mark), "{edge:?} {side}");
                }
            }
        }
        let small = icon_rect(plate(32.0), DockEdge::Bottom, 24.0);
        assert_eq!(small.top, 4.0 + 3.0);
    }

    #[test]
    fn the_pip_and_the_lane_never_meet_on_any_edge() {
        for edge in EDGES {
            for dpi in [96, 120, 144, 168, 192] {
                let scale = DpiScale::from_dots_per_inch(dpi);
                for mark in indicator_rects(plate(40.0), edge, 3, scale) {
                    assert!(
                        !overlaps(pip_rect(plate(40.0), edge), mark),
                        "{edge:?} {dpi}"
                    );
                }
            }
        }
    }

    #[test]
    fn marks_are_whole_device_pixels_and_count_up_to_three() {
        let scale = DpiScale::from_dots_per_inch(144);
        for windows in 1..6 {
            let marks = indicator_rects(plate(40.0), DockEdge::Bottom, windows, scale);
            assert_eq!(marks.len(), windows.clamp(1, 3));
            for mark in marks {
                let pixels = mark.width() * 1.5;
                assert!((pixels - pixels.round()).abs() < 0.001);
            }
        }
    }
}
