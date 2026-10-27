//! How a chip's window reads the pointer: the run chip, the guard and move
//! chips, the new screen notice, the takeover chip and the balloon banners
//! all take moves, leaving and the left button in their own DIPs.

// -- Crate Imports --
use crate::platform::{MouseButton, MouseEvent};
use crate::render::WindowSurface;
use crate::ui::PointerEvent;

/// A mouse event on a chip's window as the chip reads it, in its DIPs: moves,
/// leaving, and the left button.
pub(in crate::app::state) fn chip_pointer_event(surface: &WindowSurface, event: MouseEvent) -> Option<PointerEvent> {
    let local = |position| surface.to_bar_local(position);
    Some(match event {
        MouseEvent::Moved { position } => PointerEvent::Moved {
            position: local(position),
        },
        MouseEvent::Exited | MouseEvent::CaptureLost => PointerEvent::Exited,
        MouseEvent::Pressed {
            button: MouseButton::Left,
            position,
            ..
        } => PointerEvent::Pressed {
            position: local(position),
        },
        MouseEvent::Released {
            button: MouseButton::Left,
            position,
            ..
        } => PointerEvent::Released {
            position: local(position),
        },
        _ => return None,
    })
}
