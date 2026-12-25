//! The marks in the dock's foot, under each icon: a dot per window up to
//! three, square on console, a line for the app in front, and a filled hexagon in the call's
//! colour in place of the dots while the app calls. The line is a compositor
//! layer (`list_layers`), so it glides from icon to icon; the app's progress
//! takes the marks' place, as it does on every bar, unless its window asks for
//! attention.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::render::{DpiScale, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis};
use crate::ui::bar::spec::BarLook;
use crate::ui::bar::window_list::{CallKind, LANE_INSET, LaneLook, WindowSlot, button_lane, device_length, draw_lane, lane_rect, main_center};

/// A dot's side, the gap between two, and how far they and the line stand
/// off the plate's bottom.
const DOT: f32 = 4.0;
const DOT_GAP: f32 = 3.0;
const MOST_DOTS: usize = 3;
const MARK_INSET: f32 = 5.0;
/// The line under the app in front.
const LINE_LENGTH: f32 = 18.0;
/// A call's hexagon, and how far it stands off the plate's bottom.
const CALL_WIDTH: f32 = 12.0;
const CALL_HEIGHT: f32 = 10.0;
const CALL_POINT: f32 = 3.0;
const CALL_INSET: f32 = 2.0;

/// The dock stands on the bottom edge alone.
const EDGE: DockEdge = DockEdge::Bottom;

/// The line under the app in front, in its `column`.
pub(in crate::ui::bar) fn front_line_rect(column: LogicalRect, scale: DpiScale) -> LogicalRect {
    let length = device_length(LINE_LENGTH, scale);
    lane_rect(column, EDGE, main_center(column, EDGE, scale), length, MARK_INSET, device_length(DOT, scale))
}

/// The dots of an app with `windows` windows, one for a launch under way.
pub(super) fn dot_rects(column: LogicalRect, windows: usize, scale: DpiScale) -> Vec<LogicalRect> {
    let (dot, gap) = (device_length(DOT, scale), device_length(DOT_GAP, scale));
    let count = windows.clamp(1, MOST_DOTS);
    let total = dot * count as f32 + gap * (count - 1) as f32;
    let first = main_center(column, EDGE, scale) - total / 2.0 + dot / 2.0;
    (0..count).map(|at| lane_rect(column, EDGE, first + at as f32 * (dot + gap), dot, MARK_INSET, dot)).collect()
}

/// The hexagon of a call, in the app's `column`.
pub(super) fn call_shape(column: LogicalRect, scale: DpiScale) -> Shape {
    let bounds = lane_rect(column, EDGE, main_center(column, EDGE, scale), CALL_WIDTH, CALL_INSET, CALL_HEIGHT);
    Shape::Hexagon { bounds, point_depth: CALL_POINT, axis: ShapeAxis::Horizontal }
}

/// What an app or the "+N" tile calls as: `call` while the bar shows calls at
/// all, else attention while its mark shows.
pub(super) fn call_shown(attention: bool, call: Option<CallKind>, look: &BarLook<'_>) -> Option<CallKind> {
    call.filter(|_| look.attention.plate()).or(attention.then_some(CallKind::Attention))
}

/// What `slot` calls as; the app in front does not.
pub(super) fn slot_call(slot: &WindowSlot, look: &BarLook<'_>) -> Option<CallKind> {
    let call = slot.badge.call.map(|call| call.kind);
    call_shown(slot.attention, call, look).filter(|_| !slot.active)
}

/// Draw `slot`'s marks in its `column`; the app in front has its line alone.
pub(super) fn draw_marks(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    column: LogicalRect,
    look: &BarLook<'_>,
) -> Result<(), RenderError> {
    let (palette, scale) = (look.palette, context.dpi_scale());
    // Progress takes the marks' place, unless a window asks for attention.
    if let Some(call) = slot_call(slot, look).filter(|_| slot.attention || slot.badge.progress.is_none()) {
        return context.fill_shape(&call_shape(column, scale), Fill::Solid(look.dock_mark(call)));
    }
    if let Some(progress) = slot.badge.progress {
        // A lane keeps its own inset from the plate it is given.
        let plate = LogicalRect { bottom: column.bottom - MARK_INSET + LANE_INSET, ..column };
        let lane = LaneLook { still: look.badges.still, step: look.badges.step, active: slot.active };
        return draw_lane(context, button_lane(plate, EDGE, false, scale), progress, lane, palette);
    }
    if slot.active || (slot.windows == 0 && !slot.starting) {
        return Ok(());
    }
    let ink = match (slot.starting, slot.hung) {
        (true, _) => palette.stroke_strong,
        (_, true) => palette.text_disabled,
        _ => palette.text_primary,
    };
    for bounds in dot_rects(column, slot.windows, scale) {
        match look.spec.is_console() {
            true => context.fill_rect(bounds, ink)?,
            false => context.fill_shape(&Shape::RoundedRect { bounds, radius: bounds.width() / 2.0 }, Fill::Solid(ink))?,
        }
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{call_shape, dot_rects, front_line_rect};
    use crate::render::{DpiScale, LogicalRect, Shape};

    const COLUMN: LogicalRect = LogicalRect { left: 100.0, top: 9.0, right: 156.0, bottom: 80.0 };

    #[test]
    fn a_dot_stands_for_each_window_up_to_three_centred_in_the_foot() {
        for dots in [96, 120, 144, 192] {
            let scale = DpiScale::from_dots_per_inch(dots);
            for (windows, count) in [(1, 1), (2, 2), (3, 3), (9, 3)] {
                let marks = dot_rects(COLUMN, windows, scale);
                assert_eq!(marks.len(), count, "{dots}: {windows} windows");
                let middle = (marks[0].left + marks[count - 1].right) / 2.0;
                assert!((middle - 128.0).abs() <= 1.0, "{dots}: {windows} windows at {middle}");
                assert!(marks.iter().all(|dot| (dot.width() - dot.height()).abs() < 0.01), "{dots}: round");
                assert!(marks.windows(2).all(|pair| pair[0].right < pair[1].left), "{dots}: apart");
            }
        }
    }

    #[test]
    fn a_line_is_far_longer_than_a_dot_and_a_call_is_taller_than_one() {
        for dots in [96, 120, 144, 192] {
            let scale = DpiScale::from_dots_per_inch(dots);
            let (line, three) = (front_line_rect(COLUMN, scale), dot_rects(COLUMN, 3, scale));
            assert!(line.width() > three[0].width() * 4.0, "{dots}");
            assert!((line.bottom - three[0].bottom).abs() < 0.01, "{dots}: they stand level");
            let Shape::Hexagon { bounds, .. } = call_shape(COLUMN, scale) else {
                panic!("{dots}: a call is a hexagon");
            };
            assert!(bounds.height() > three[0].height() * 2.0 && bounds.bottom <= COLUMN.bottom, "{dots}: {bounds:?}");
            assert!(bounds.top > COLUMN.top + 9.0 + 48.0, "{dots}: clear of the icon");
        }
    }
}
