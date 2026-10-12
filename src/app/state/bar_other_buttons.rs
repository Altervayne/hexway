//! The bar's other buttons: a middle or right press or release on a window
//! button opens a new window or the button's menu, the middle button off them
//! goes to a status element, and a right click away from them opens the
//! bar's own menu. Also the end of dragged buttons' flight home.

// -- Crate Imports --
use super::AppState;
use super::timers::DRAG_FLIGHT_TIMER;
use crate::app::windows::clicks::{ClickButton, ClickInput};
use crate::platform::{MouseButton, MouseEvent, PointerModifiers, WindowHandle};
use crate::ui::{StatusPointer, WindowButtonHit};

impl AppState {
    /// A middle or right press or release on a bar: a press samples what was
    /// active and hides Start; a release on the button it went down on opens
    /// a new window (middle) or the button's menu (right). Off the window
    /// buttons, the middle button goes to a status element. Returns whether
    /// the event was one of these.
    pub(super) fn on_bar_other_button(&mut self, window: WindowHandle, event: MouseEvent) -> bool {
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
        let mut gesture = None;
        let hit = self.bar_for(window).and_then(|bar_instance| {
            let local = bar_instance.surface.to_bar_local(position);
            let hit = bar_instance.bar.window_button_at(local);
            if hit.is_none() && button == MouseButton::Middle {
                gesture = bar_instance.bar.on_status_pointer(if pressed {
                    StatusPointer::MiddlePressed { position: local }
                } else {
                    StatusPointer::MiddleReleased { position: local }
                });
            }
            hit
        });
        if let Some(gesture) = gesture {
            self.on_status_gesture(window, gesture);
        }
        if pressed {
            self.follow_card_hover(window, true);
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
                let status = self.bar_for(window).and_then(|bar| bar.bar.status_kind_at(at));
                self.open_bar_menu(window, at, status);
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

pub(super) fn click_input(button: ClickButton, modifiers: PointerModifiers) -> ClickInput {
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
