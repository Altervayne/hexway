//! Input for the window list surface: its pointer events, in its own DIPs, and
//! the keys it takes while it has the focus, folded into the surface and acted
//! on.

// -- Crate Imports --
use super::AppState;
use crate::platform::{Key, KeyEvent, MouseButton, MouseEvent};
use crate::render::{DpiScale, LogicalPoint};
use crate::ui::{FlyoutKey, FlyoutPointer};

impl AppState {
    /// A pointer event reached the surface.
    pub(super) fn on_flyout_mouse_input(&mut self, event: MouseEvent) {
        if !self.flyout.visible {
            return;
        }
        let scale = DpiScale::from_dots_per_inch(self.flyout.handle.dpi());
        let local = |position: crate::platform::PhysicalPoint| LogicalPoint {
            x: scale.physical_to_logical(position.x),
            y: scale.physical_to_logical(position.y),
        };
        let pointer = match event {
            MouseEvent::Moved { position } => FlyoutPointer::Moved(local(position)),
            MouseEvent::Exited | MouseEvent::CaptureLost => FlyoutPointer::Exited,
            MouseEvent::Pressed {
                button: MouseButton::Left,
                position,
                ..
            } => FlyoutPointer::Pressed(local(position)),
            MouseEvent::Released {
                button: MouseButton::Left,
                position,
                ..
            } => FlyoutPointer::Released(local(position)),
            MouseEvent::Wheel { delta, .. } => {
                let total = self.flyout.wheel_rest + delta;
                self.flyout.wheel_rest = total % 120;
                if total / 120 == 0 {
                    return;
                }
                FlyoutPointer::Wheel(total / 120)
            }
            _ => return,
        };
        let Some(flyout) = &mut self.flyout.flyout else {
            return;
        };
        let outcome = flyout.on_pointer(pointer);
        self.act_on_flyout_outcome(outcome);
    }

    /// A key reached the surface.
    pub(super) fn on_flyout_key(&mut self, event: KeyEvent) {
        let key = match event {
            KeyEvent::Pressed { key, repeat, .. } => match key {
                Key::ArrowUp | Key::ArrowLeft => FlyoutKey::Up,
                Key::ArrowDown | Key::ArrowRight => FlyoutKey::Down,
                Key::Home => FlyoutKey::Home,
                Key::End => FlyoutKey::End,
                Key::Enter => FlyoutKey::Enter { repeat },
                Key::Escape => FlyoutKey::Escape,
                _ => return,
            },
            KeyEvent::Released { key: Key::Enter } => FlyoutKey::EnterReleased,
            _ => return,
        };
        let Some(flyout) = &mut self.flyout.flyout else {
            return;
        };
        let outcome = flyout.on_key(key);
        self.act_on_flyout_outcome(outcome);
    }
}
