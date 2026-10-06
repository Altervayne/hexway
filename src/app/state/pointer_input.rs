//! Pointer routing: a mouse event delivered to a bar or to the hub, converted to
//! that surface's logical space, folded into its ui state, and its outcome acted
//! on.

// -- Crate Imports --
use super::AppState;
use crate::platform::{MouseButton, MouseEvent, WindowHandle};
use crate::ui::{HubPointerEvent, PointerEvent, WidgetAction};

// #################
// # Pointer input #
// #################

impl AppState {
    /// Route a pointer event delivered to a bar. Bars never take activation, so
    /// the hub cannot learn of a bar click by losing focus: any press on a bar,
    /// with any button, hides an open hub, except a left press on a Start
    /// button. A click on the Start button that opened the hub closes it; a
    /// click on another bar's Start button opens it from that bar. The hub is
    /// opened here, where the click's anchor and owning bar are in hand; every
    /// other action goes through `dispatch_action`.
    pub(super) fn on_bar_mouse_input(&mut self, window: WindowHandle, event: MouseEvent) {
        if let MouseEvent::Pressed { button, .. } = event {
            if button != MouseButton::Left {
                if self.hub.visible {
                    self.hide_hub();
                }
                return;
            }
        }
        // Fold the event into the bar in a tight scope, so the bar's borrow ends
        // before the hub or an action needs `self`.
        let outcome = {
            let Some(bar_instance) = self.bar_for(window) else {
                return;
            };
            // Convert the physical client point to bar-local DIPs with the surface's
            // stored DPI (not a fresh query), so the hit-test space matches the
            // drawn frame across any brief DPI-change/repaint gap. `Exited` carries
            // no point; a bar has nothing to scroll, so a wheel notch is ignored.
            let pointer_event = match event {
                MouseEvent::Moved { position } => PointerEvent::Moved {
                    position: bar_instance.surface.to_bar_local(position),
                },
                MouseEvent::Exited => PointerEvent::Exited,
                MouseEvent::Pressed {
                    button: MouseButton::Left,
                    position,
                } => PointerEvent::Pressed {
                    position: bar_instance.surface.to_bar_local(position),
                },
                MouseEvent::Released {
                    button: MouseButton::Left,
                    position,
                } => PointerEvent::Released {
                    position: bar_instance.surface.to_bar_local(position),
                },
                MouseEvent::Pressed { .. }
                | MouseEvent::Released { .. }
                | MouseEvent::Wheel { .. } => return,
            };
            bar_instance.bar.on_mouse(pointer_event)
        };

        // Repaint only on a visual transition, keeping idle input churn-free.
        if outcome.needs_redraw {
            window.invalidate_all();
        }

        if self.hub.visible && outcome.pressed && !outcome.pressed_hub_toggle {
            self.hide_hub();
        }
        // The Start button toggles the hub against its own rect; every other
        // click hands its intent to the single dispatch site.
        match outcome.action {
            WidgetAction::OpenCommandHub if self.hub.opened_from == Some(window) => {
                self.hide_hub();
            }
            WidgetAction::OpenCommandHub => {
                if self.hub.visible {
                    self.hide_hub();
                }
                self.open_hub(window, outcome.anchor);
            }
            action => self.dispatch_action(action),
        }
    }

    /// Route a pointer event delivered to the hub: hover/click select and activate
    /// rows, the wheel scrolls the list. A completed activation hides the hub
    /// before it runs, so the panel is gone before a launch pumps messages.
    pub(super) fn on_hub_mouse_input(&mut self, event: MouseEvent) {
        let outcome = {
            // Convert the physical client point to hub-local DIPs the same way the
            // bar does; the wheel carries only its delta (its position is
            // screen-space and the hub scrolls the whole list).
            let pointer_event = match event {
                MouseEvent::Moved { position } => HubPointerEvent::Moved {
                    position: self.hub.surface.to_bar_local(position),
                },
                MouseEvent::Exited => HubPointerEvent::Exited,
                MouseEvent::Pressed {
                    button: MouseButton::Left,
                    position,
                } => HubPointerEvent::Pressed {
                    position: self.hub.surface.to_bar_local(position),
                },
                MouseEvent::Released {
                    button: MouseButton::Left,
                    position,
                } => HubPointerEvent::Released {
                    position: self.hub.surface.to_bar_local(position),
                },
                MouseEvent::Wheel { delta, .. } => HubPointerEvent::Wheel { delta },
                // The hub's rows answer the left button only.
                MouseEvent::Pressed { .. } | MouseEvent::Released { .. } => return,
            };
            self.hub.hub.on_pointer(pointer_event)
        };

        if outcome.needs_redraw {
            self.hub.handle.invalidate_all();
        }
        if outcome.action != WidgetAction::None {
            self.hide_hub();
            self.dispatch_action(outcome.action);
        }
    }
}
