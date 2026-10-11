//! Pointer routing for the bars: a mouse event delivered to a bar, converted to
//! its logical space, folded into its ui state, and its outcome acted on; the
//! window button it rests on goes to the previews.
//! Start's pointer is routed in `start_input`; the window list surface's in
//! `flyout_input`.

// -- Crate Imports --
use super::AppState;
use super::start_lifecycle::StartSource;
use super::timers::{DRAG_FLIGHT, DRAG_FLIGHT_TIMER};
use crate::app::windows::clicks::{ClickButton, ClickInput};
use crate::platform::{MouseButton, MouseEvent, PointerModifiers, WindowHandle};
use crate::ui::{PointerEvent, StatusPointer, WidgetAction, WindowButtonHit};

// #################
// # Pointer input #
// #################

impl AppState {
    /// Route a pointer event delivered to a bar. Bars never take activation, so
    /// Start cannot learn of a bar click by losing focus: any press on a bar,
    /// with any button, hides an open Start at once, except a left press on a
    /// Start button. A click on the Start button Start opened from closes it; a
    /// click on another bar's Start button opens it from that bar. What was
    /// active is read at a press on a window button before anything moves the
    /// foreground; the click acts at the release.
    pub(super) fn on_bar_mouse_input(&mut self, window: WindowHandle, event: MouseEvent) {
        if self.on_move_bar_mouse(window, event)
            || self.on_pop_mouse(window, event)
            || self.on_bar_other_button(window, event)
        {
            return;
        }
        // Fold the event into the bar in a tight scope, so the bar's borrow ends
        // before Start or an action needs `self`.
        let outcome = {
            let Some(bar_instance) = self.bar_for(window) else {
                return;
            };
            // Convert the physical client point to bar-local DIPs with the surface's
            // stored DPI (not a fresh query), so the hit-test space matches the
            // drawn frame across any brief DPI-change/repaint gap. The wheel goes
            // only to a status element.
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
                MouseEvent::Wheel { position, delta, .. } => {
                    let position = local(position);
                    bar_instance
                        .bar
                        .on_status_pointer(StatusPointer::Wheel { position, delta });
                    return;
                }
                MouseEvent::Pressed { .. } | MouseEvent::Released { .. } => return,
            };
            bar_instance.bar.on_mouse(pointer_event)
        };

        // Repaint only on a visual transition, keeping idle input churn-free.
        if outcome.needs_redraw {
            window.invalidate_all();
        }
        let hovered = self
            .bar_for(window)
            .and_then(|instance| instance.bar.hovered_window_button());
        match event {
            MouseEvent::Moved { .. } | MouseEvent::Exited => self.on_bar_hover(window, hovered),
            MouseEvent::Pressed { .. } => self.cancel_preview_wait(),
            _ => {}
        }
        let (dragging, aimed) = self.bar_for(window).map_or((false, false), |instance| {
            (instance.bar.is_dragging(), instance.bar.merge_aim().is_some())
        });
        self.hold_escape_while_dragging();
        if outcome.merge_rest {
            self.on_merge_rest(window);
        } else if !aimed && self.merge_tip_shown() {
            self.end_merge_tip();
        }
        if dragging && self.preview_showing().is_some() && !self.merge_tip_shown() {
            self.close_flyout(false);
        }

        if let Some(hit) = outcome.window_press {
            self.sample_window_press(window, hit);
        } else if outcome.pressed && self.flyout.visible {
            self.close_flyout(true);
        }
        if self.start.visible && outcome.pressed && !outcome.pressed_start_toggle {
            self.hide_start_now();
        }
        if outcome.flying_home {
            let _ = self
                .host
                .handle()
                .start_interval_timer(DRAG_FLIGHT_TIMER, DRAG_FLIGHT);
        }
        if let Some(drop) = outcome.merge {
            self.on_merge_drop(window, drop);
            return;
        }
        if let Some((key, index)) = outcome.reorder {
            self.reorder_slot(window, key, index);
            return;
        }
        if let (Some(hit), MouseEvent::Released { modifiers, .. }) = (outcome.window_click, event) {
            self.on_window_button_click(window, hit, click_input(ClickButton::Primary, modifiers));
            return;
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
                self.close_flyout(true);
                if let Some(anchor) = outcome.anchor {
                    self.open_start(StartSource::Bar { window, anchor });
                }
            }
            action => self.dispatch_action(action),
        }
    }

    /// A middle or right press or release on a bar: a press samples what was
    /// active and hides Start; a release on the button it went down on opens
    /// a new window (middle) or the button's menu (right). Off the window
    /// buttons, the middle button goes to a status element. Returns whether
    /// the event was one of these.
    fn on_bar_other_button(&mut self, window: WindowHandle, event: MouseEvent) -> bool {
        let (button, position, modifiers, pressed) = match event {
            MouseEvent::Pressed {
                button,
                position,
                modifiers,
                ..
            } if button != MouseButton::Left => (button, position, modifiers, true),
            MouseEvent::Released {
                button,
                position,
                modifiers,
            } if button != MouseButton::Left => (button, position, modifiers, false),
            _ => return false,
        };
        let hit = self.bar_for(window).and_then(|bar_instance| {
            let local = bar_instance.surface.to_bar_local(position);
            let hit = bar_instance.bar.window_button_at(local);
            if hit.is_none() && button == MouseButton::Middle {
                bar_instance.bar.on_status_pointer(if pressed {
                    StatusPointer::MiddlePressed { position: local }
                } else {
                    StatusPointer::MiddleReleased { position: local }
                });
            }
            hit
        });
        if pressed {
            self.windows.other_press = hit.map(|hit| (window, hit, button));
            self.windows.menu_press = (hit.is_none() && button == MouseButton::Right).then_some(window);
            match hit {
                Some(hit) => self.sample_window_press(window, hit),
                None => self.close_flyout(true),
            }
            if self.start.visible {
                self.hide_start_now();
            }
            return true;
        }
        let pressed_here = self.windows.other_press.take();
        let menu_press = self.windows.menu_press.take();
        if hit.is_none() && button == MouseButton::Right && menu_press == Some(window) {
            let at = self.bar_for(window).map(|bar| bar.surface.to_bar_local(position));
            if let Some(at) = at {
                self.open_bar_menu(window, at);
            }
            return true;
        }
        let Some(hit) = hit.filter(|hit| pressed_here == Some((window, *hit, button))) else {
            return true;
        };
        match (button, hit) {
            (MouseButton::Middle, _) => {
                self.on_window_button_click(
                    window,
                    hit,
                    click_input(ClickButton::Middle, modifiers),
                );
            }
            (
                MouseButton::Right,
                WindowButtonHit::Slot(key)
                | WindowButtonHit::Child { slot: key, .. }
                | WindowButtonHit::NewWindow(key),
            ) => {
                let active = self
                    .windows
                    .press
                    .take()
                    .and_then(|press| press.active.previous);
                self.open_window_menu(window, key, active);
            }
            _ => {}
        }
        true
    }
}

fn click_input(button: ClickButton, modifiers: PointerModifiers) -> ClickInput {
    ClickInput {
        button,
        control: modifiers.control,
        shift: modifiers.shift,
    }
}

impl AppState {
    /// Dragged buttons finished flying home: they rest in their bars again.
    pub(super) fn on_drag_flight_timer(&mut self) {
        self.host.handle().stop_timer(DRAG_FLIGHT_TIMER);
        for instance in &mut self.bars {
            if instance.bar.end_flight() {
                instance.handle.invalidate_all();
            }
        }
    }
}
