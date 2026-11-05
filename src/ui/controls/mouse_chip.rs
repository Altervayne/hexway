//! The picture on a chip that stands for the mouse: a small mouse with the
//! button the gesture presses filled in, or the wheel. It sits left of the
//! chip's word, and the word alone still says the gesture.

// -- Crate Imports --
use crate::render::{Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape};
use crate::shortcuts::Pointer;

/// The picture's side, and the room it takes in a chip with the gap after it.
pub(super) const SIDE: f32 = 12.0;
pub(super) const MOUSE_ROOM: f32 = SIDE + 3.0;

/// Draw the picture for `pointer` with its top left at `origin`.
pub(super) fn draw_mouse(
    context: &mut RenderContext<'_>,
    pointer: Pointer,
    origin: LogicalPoint,
    ink: Color,
) -> Result<(), RenderError> {
    let at = |x: f32, y: f32| LogicalPoint { x: origin.x + x, y: origin.y + y };
    let rect = |left: f32, top: f32, right: f32, bottom: f32| LogicalRect {
        left: origin.x + left,
        top: origin.y + top,
        right: origin.x + right,
        bottom: origin.y + bottom,
    };
    let body = Shape::RoundedRect { bounds: rect(3.0, 1.5, 9.0, 10.5), radius: 3.0 };
    context.stroke_shape(&body, 1.0, ink)?;
    context.draw_line(at(6.0, 1.5), at(6.0, 5.5), 1.0, ink)?;
    context.draw_line(at(3.0, 5.5), at(9.0, 5.5), 1.0, ink)?;
    let pressed = match pointer {
        Pointer::Click | Pointer::Drag => Shape::RoundedRect { bounds: rect(3.0, 1.5, 6.0, 5.5), radius: 1.5 },
        Pointer::Wheel => Shape::RoundedRect { bounds: rect(5.25, 2.5, 6.75, 5.0), radius: 0.75 },
    };
    context.fill_shape(&pressed, Fill::Solid(ink))
}
