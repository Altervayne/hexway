//! The pointer on the closed notch: resting there it says what the shelf
//! holds, unless Start or a panel is open, and a click opens its card. Its
//! presses and wheel go on to the bar it hangs from, whose free middle this
//! is, so they close there what they always did. An open one takes them all
//! (`card`).

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use crate::platform::{MouseButton, MouseEvent, WindowHandle};

impl AppState {
    /// Returns whether `window` is the notch's.
    pub(in crate::app::state) fn on_notch_mouse(&mut self, window: WindowHandle, event: MouseEvent) -> bool {
        let quiet = self.notch_is_quiet();
        let Some(instance) = self.shelf.notch.as_mut().filter(|notch| notch.handle == window) else {
            return false;
        };
        if instance.notch.is_open() {
            self.on_card_mouse(event);
            return true;
        }
        let on = match event {
            MouseEvent::Moved { .. } => !quiet,
            MouseEvent::Exited | MouseEvent::CaptureLost => false,
            // Both windows start at the same corner, at one scale.
            MouseEvent::Pressed { .. } | MouseEvent::Released { .. } | MouseEvent::Wheel { .. } => {
                let bar = instance.bar;
                let on_it = |position| {
                    let at = instance.surface.to_bar_local(position);
                    instance.reach.iter().any(|part| part.contains(at))
                };
                let clicked = matches!(event, MouseEvent::Released { button: MouseButton::Left, position, .. } if on_it(position));
                if matches!(event, MouseEvent::Pressed { button: MouseButton::Left, .. }) {
                    // Read before the press closes what is in front.
                    self.shelf.press = Some(self.front_at_press());
                }
                self.on_bar_mouse_input(bar, event);
                if matches!(event, MouseEvent::Released { button: MouseButton::Left, .. })
                    && let Some(return_to) = self.shelf.press.take().filter(|_| clicked)
                {
                    self.open_shelf_card(return_to);
                }
                return true;
            }
        };
        if instance.notch.point(on, Instant::now()) {
            self.draw_notch_now();
        }
        true
    }
}
