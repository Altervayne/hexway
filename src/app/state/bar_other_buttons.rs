//! The bar's other buttons: a middle or right press or release on a window
//! button opens a new window or the button's menu, the middle button off them
//! goes to a status element, a right click on Start opens the Quick Link menu
//! (a second one closes it), and one elsewhere away from them the bar's own
//! menu. Also the end of dragged buttons' flight home.

// -- Crate Imports --
use super::AppState;
use super::start_close::StartClose;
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
        let (mut gesture, mut on_start) = (None, false);
        let hit = self.bar_for(window).and_then(|bar_instance| {
            let local = bar_instance.surface.to_bar_local(position);
            let hit = bar_instance.bar.on_other_button(local, pressed);
            on_start = hit.is_none() && bar_instance.bar.start_button_at(local);
            if !pressed && bar_instance.bar.magnify_runs() {
                bar_instance.handle.invalidate_all();
            }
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
            let right = hit.is_none() && button == MouseButton::Right;
            let menu = right.then(|| right_menu(on_start, self.quick_link_open())).flatten();
            self.windows.menu_press = menu.map(|menu| (window, menu));
            match hit {
                Some(hit) => self.sample_window_press(window, hit),
                None => self.close_flyout(true),
            }
            self.close_start(StartClose::GiveBack);
            return true;
        }
        let pressed_here = self.windows.other_press.take();
        let menu_press = self.windows.menu_press.take().filter(|(on, _)| *on == window);
        if let (None, MouseButton::Right, Some((_, menu))) = (hit, button, menu_press) {
            match menu {
                RightMenu::QuickLink => self.open_quick_link(window),
                RightMenu::Bar => {
                    let at = self.bar_for(window).map(|bar| bar.surface.to_bar_local(position));
                    if let Some(at) = at {
                        let status = self.bar_for(window).and_then(|bar| bar.bar.status_kind_at(at));
                        self.open_bar_menu(window, at, status);
                    }
                }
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

/// The menu a right press away from the window buttons opens at its release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RightMenu {
    QuickLink,
    Bar,
}

/// What a right press opens, `on_start` or elsewhere on the bar: a second one
/// on Start while the Quick Link menu is open only closes it.
fn right_menu(on_start: bool, quick_link_open: bool) -> Option<RightMenu> {
    match (on_start, quick_link_open) {
        (true, true) => None,
        (true, false) => Some(RightMenu::QuickLink),
        (false, _) => Some(RightMenu::Bar),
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RightMenu, right_menu};

    #[test]
    fn a_right_click_on_start_opens_the_quick_link_menu_and_a_second_one_closes_it() {
        assert_eq!(right_menu(true, false), Some(RightMenu::QuickLink));
        assert_eq!(right_menu(true, true), None, "its press closed the menu; its release opens nothing");
        assert_eq!(right_menu(false, true), Some(RightMenu::Bar), "elsewhere on the bar, the bar's menu");
        assert_eq!(right_menu(false, false), Some(RightMenu::Bar));
    }
}
