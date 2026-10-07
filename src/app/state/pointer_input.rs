//! Pointer routing for the bars: a mouse event delivered to a bar, converted to
//! its logical space, folded into its ui state, and its outcome acted on.
//! Start's pointer is routed in `start_input`.

// -- Crate Imports --
use super::AppState;
use super::start_lifecycle::StartSource;
use crate::platform::{MouseButton, MouseEvent, WindowHandle};
use crate::ui::{PointerEvent, WidgetAction};

// #################
// # Pointer input #
// #################

impl AppState {
    /// Route a pointer event delivered to a bar. Bars never take activation, so
    /// Start cannot learn of a bar click by losing focus: any press on a bar,
    /// with any button, hides an open Start at once, except a left press on a
    /// Start button. A click on the Start button Start opened from closes it; a
    /// click on another bar's Start button opens it from that bar.
    pub(super) fn on_bar_mouse_input(&mut self, window: WindowHandle, event: MouseEvent) {
        if let MouseEvent::Pressed { button, .. } = event {
            if button != MouseButton::Left {
                if self.start.visible {
                    self.hide_start_now();
                }
                return;
            }
        }
        // Fold the event into the bar in a tight scope, so the bar's borrow ends
        // before Start or an action needs `self`.
        let outcome = {
            let Some(bar_instance) = self.bar_for(window) else {
                return;
            };
            // Convert the physical client point to bar-local DIPs with the surface's
            // stored DPI (not a fresh query), so the hit-test space matches the
            // drawn frame across any brief DPI-change/repaint gap. A bar has
            // nothing to scroll, so a wheel notch is ignored.
            let local = |position| bar_instance.surface.to_bar_local(position);
            let pointer_event = match event {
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
                MouseEvent::Pressed { .. }
                | MouseEvent::Released { .. }
                | MouseEvent::Wheel { .. } => {
                    return;
                }
            };
            bar_instance.bar.on_mouse(pointer_event)
        };

        // Repaint only on a visual transition, keeping idle input churn-free.
        if outcome.needs_redraw {
            window.invalidate_all();
        }

        if self.start.visible && outcome.pressed && !outcome.pressed_start_toggle {
            self.hide_start_now();
        }
        // The Start button toggles Start against its own rect; every other
        // click hands its intent to the single dispatch site.
        match outcome.action {
            WidgetAction::OpenStart
                if self.start.visible && self.start.opened_from == Some(window) =>
            {
                self.hide_start_now();
            }
            WidgetAction::OpenStart => {
                if self.start.visible {
                    self.hide_start_now();
                }
                if let Some(anchor) = outcome.anchor {
                    self.open_start(StartSource::Bar { window, anchor });
                }
            }
            action => self.dispatch_action(action),
        }
    }
}
