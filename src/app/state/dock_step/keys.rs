//! The keys on a bar: the arrows and Tab move the focus, Enter and Space do
//! what a click on the element does, the Menu key and Shift+F10 what a right
//! click does, and Escape gives the keyboard back. The bar sees a press and a
//! release at the element's middle, as from the mouse, so nothing it opens is
//! told apart. What opens, and a window asked to come forward, has the front
//! then; after anything else it goes back.

// -- Crate Imports --
use super::super::AppState;
use super::KeyStop;
use super::rules::{AfterPress, after_press};
use crate::platform::{Key, KeyEvent, MouseButton, MouseEvent, PointerKind, PointerModifiers, WindowHandle, typed_key_is_held};
use crate::tray::TrayGesture;
use crate::ui::KeyMove;

/// What a key does on a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BarKey {
    Move(KeyMove),
    Press,
    Menu,
    Leave,
}

/// What the key of `event` means, `held` being whether a typed one was down
/// already.
fn bar_key(event: KeyEvent, held: bool) -> Option<BarKey> {
    let (key, repeat, modifiers) = match event {
        KeyEvent::Pressed { key, repeat, modifiers } => (key, repeat, modifiers),
        KeyEvent::Character(' ') if !held => return Some(BarKey::Press),
        _ => return None,
    };
    Some(match key {
        Key::Escape => BarKey::Leave,
        Key::Tab if modifiers.shift => BarKey::Move(KeyMove::Previous),
        Key::ArrowLeft | Key::ArrowUp => BarKey::Move(KeyMove::Previous),
        Key::ArrowRight | Key::ArrowDown | Key::Tab => BarKey::Move(KeyMove::Next),
        Key::Home => BarKey::Move(KeyMove::First),
        Key::End => BarKey::Move(KeyMove::Last),
        Key::Enter if !repeat => BarKey::Press,
        Key::Apps if !repeat => BarKey::Menu,
        Key::F10 if modifiers.shift && !repeat => BarKey::Menu,
        _ => return None,
    })
}

impl AppState {
    /// A key reached `window`, the holder's or another.
    pub(in crate::app::state) fn on_bar_key(&mut self, window: WindowHandle, event: KeyEvent) {
        let Some(stop) = self.dock_step.stop.filter(|_| self.is_key_holder(window)) else {
            return;
        };
        match bar_key(event, typed_key_is_held()) {
            Some(BarKey::Move(to)) => {
                if let Some(instance) = self.bar_for(stop.bar)
                    && instance.bar.move_key_focus(to)
                {
                    stop.bar.invalidate_all();
                }
            }
            Some(BarKey::Press) => self.press_focused(stop, MouseButton::Left),
            Some(BarKey::Menu) => self.press_focused(stop, MouseButton::Right),
            Some(BarKey::Leave) => self.end_key_stop(true),
            None => {}
        }
    }

    /// Click the focused element with `button`.
    fn press_focused(&mut self, stop: KeyStop, button: MouseButton) {
        if self.bars_are_busy() {
            return;
        }
        let Some(instance) = self.bar_for(stop.bar) else {
            return;
        };
        let Some(point) = instance.bar.key_focus_point() else {
            return;
        };
        let position = instance.surface.to_client(point);
        // Its app opens what it opens once it has the message: the front is
        // where a click finds it, so the app's own window or menu comes last.
        if let Some(id) = instance.bar.key_focused_tray_icon() {
            let corner = stop.bar.screen_bounds();
            let gesture = if button == MouseButton::Right { TrayGesture::KeyMenu } else { TrayGesture::KeySelect };
            self.end_key_stop(true);
            self.deliver_tray(id, gesture, (corner.left + position.x, corner.top + position.y));
            return;
        }
        let modifiers = PointerModifiers::default();
        (self.dock_step.acting, self.dock_step.front_asked) = (true, false);
        self.on_bar_mouse_input(stop.bar, MouseEvent::Pressed { button, position, modifiers, kind: PointerKind::Mouse, front: None });
        self.on_bar_mouse_input(stop.bar, MouseEvent::Released { button, position, modifiers });
        self.on_bar_mouse_input(stop.bar, MouseEvent::Exited);
        self.dock_step.acting = false;
        match after_press(button, self.dock_step.front_asked, self.front_now()) {
            AfterPress::Stay => self.end_lost_key_stop(),
            AfterPress::GiveBack => self.end_key_stop(true),
            AfterPress::HandOver => self.end_key_stop(false),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarKey, bar_key};
    use crate::platform::{Key, KeyEvent, KeyModifiers};
    use crate::ui::KeyMove;

    fn pressed(key: Key, shift: bool, repeat: bool) -> Option<BarKey> {
        bar_key(KeyEvent::Pressed { key, modifiers: KeyModifiers { shift, ..KeyModifiers::default() }, repeat }, false)
    }

    #[test]
    fn the_arrows_move_enter_opens_the_menu_key_opens_the_menu_and_escape_leaves() {
        for (key, to) in [
            (Key::ArrowLeft, KeyMove::Previous),
            (Key::ArrowUp, KeyMove::Previous),
            (Key::ArrowRight, KeyMove::Next),
            (Key::ArrowDown, KeyMove::Next),
            (Key::Tab, KeyMove::Next),
            (Key::Home, KeyMove::First),
            (Key::End, KeyMove::Last),
        ] {
            assert_eq!(pressed(key, false, false), Some(BarKey::Move(to)), "{key:?}");
            assert_eq!(pressed(key, false, true), Some(BarKey::Move(to)), "{key:?} held");
        }
        assert_eq!(pressed(Key::Tab, true, false), Some(BarKey::Move(KeyMove::Previous)));
        assert_eq!(pressed(Key::Enter, false, false), Some(BarKey::Press));
        assert_eq!(pressed(Key::Apps, false, false), Some(BarKey::Menu));
        assert_eq!((pressed(Key::F10, true, false), pressed(Key::F10, false, false)), (Some(BarKey::Menu), None));
        assert_eq!(pressed(Key::Escape, false, false), Some(BarKey::Leave));
    }

    #[test]
    fn a_key_held_down_opens_once_and_nothing_else_does_anything() {
        assert_eq!([Key::Enter, Key::Apps].map(|key| pressed(key, false, true)), [None, None]);
        assert_eq!(bar_key(KeyEvent::Character(' '), false), Some(BarKey::Press));
        assert_eq!(bar_key(KeyEvent::Character(' '), true), None);
        assert_eq!(bar_key(KeyEvent::Character('a'), false), None);
        assert_eq!(bar_key(KeyEvent::Released { key: Key::Escape }, false), None);
        assert_eq!(pressed(Key::Delete, false, false), None);
    }
}
