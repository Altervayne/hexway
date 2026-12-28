//! The open card: the notch's window takes the keyboard for as long as it is
//! open, as the window list's surface does, and gives the front back to the
//! app that had it when the card is closed by a key, by the notch or by a
//! press on a bar. A click elsewhere has closed it by moving the front, which
//! stays where it went. Here too is what its parts do.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::dock_step::give_front_exactly;
use super::content::Notice;
use crate::platform::{
    Foreground, ForeignWindow, Key, KeyEvent, MouseButton, MouseEvent, WindowHandle, foreground, return_focus, typed_key_is_held,
};
use crate::ui::{CardAct, CardKey, CardOutcome, CardPointer};

/// A turn of one notch of the wheel.
const WHEEL_NOTCH: f32 = 120.0;

/// What the key of `event` means on the open card, `held` being whether a
/// typed one was down already.
pub(super) fn card_key(event: KeyEvent, held: bool) -> Option<CardKey> {
    let (key, repeat, modifiers) = match event {
        KeyEvent::Pressed { key, repeat, modifiers } => (key, repeat, modifiers),
        KeyEvent::Character(' ') if !held => return Some(CardKey::Press),
        _ => return None,
    };
    let command = modifiers.control && !modifiers.alt && !repeat;
    Some(match key {
        Key::Escape => CardKey::Close,
        Key::Tab if modifiers.shift => CardKey::Back,
        Key::Tab => CardKey::Next,
        Key::ArrowLeft => CardKey::Left,
        Key::ArrowRight => CardKey::Right,
        Key::ArrowUp => CardKey::Up,
        Key::ArrowDown => CardKey::Down,
        Key::Home => CardKey::First,
        Key::End => CardKey::Last,
        Key::Enter if !repeat => CardKey::Press,
        Key::Delete if !repeat => CardKey::Remove,
        Key::Letter('V') if command => CardKey::Paste,
        Key::Letter('Z') if command => CardKey::Undo,
        _ => return None,
    })
}

impl AppState {
    pub(super) fn shelf_card_open(&self) -> bool {
        self.shelf.notch.as_ref().is_some_and(|instance| instance.notch.is_open())
    }

    /// Whether the card's own file dialog is up, or closed with its answer
    /// still to come: the card and its window stay until then.
    pub(in crate::app::state) fn shelf_dialog_up(&self) -> bool {
        self.shelf.asking
    }

    /// What the front goes back to when the open card closes.
    pub(in crate::app::state) fn shelf_card_front(&self) -> (bool, Option<ForeignWindow>) {
        let in_front = self.shelf.notch.as_ref().is_some_and(|instance| instance.notch.is_open() && instance.handle.is_foreground());
        (in_front, self.shelf.return_to)
    }

    /// Whether the notch shows on the bar `bar`, for the keyboard to go to.
    pub(in crate::app::state) fn shelf_shows_on(&self, bar: WindowHandle) -> bool {
        self.shelf.notch.as_ref().is_some_and(|instance| instance.shown && instance.bar == bar)
    }

    /// The bar the open card hangs from, while the card is in front.
    pub(in crate::app::state) fn shelf_card_bar(&self) -> Option<WindowHandle> {
        self.shelf.notch.as_ref().filter(|instance| instance.notch.is_open() && instance.handle.is_foreground()).map(|instance| instance.bar)
    }

    /// Open the card for the keyboard, the front to go back to `return_to`,
    /// with its first part focused.
    pub(in crate::app::state) fn open_shelf_card_by_keyboard(&mut self, return_to: Option<ForeignWindow>) {
        // One a drop opened has no keyboard: it opens again with it.
        if self.shelf.unfocused {
            self.close_shelf_card(false);
        }
        self.shelf.by_step = true;
        self.open_shelf_card(return_to);
        self.shelf.by_step = self.shelf_card_open();
        if let Some(instance) = self.shelf.notch.as_mut().filter(|instance| instance.notch.is_open()) {
            let outcome = instance.notch.card_key(CardKey::First);
            self.act_on_card_outcome(outcome);
        }
    }

    /// Open the card, the front to go back to `return_to`.
    pub(super) fn open_shelf_card(&mut self, return_to: Option<ForeignWindow>) {
        if self.render_device_lost {
            return;
        }
        let catalog = self.catalog();
        let content = self.shelf_content();
        let Some(instance) = self.shelf.notch.as_mut().filter(|instance| instance.shown && !instance.notch.is_open()) else {
            return;
        };
        let measure = self.render_device.text_core().measure_context();
        instance.notch.open(&content, (catalog, &measure), Instant::now());
        if !self.bring_card_to_front(return_to) {
            let by_step = self.shelf.by_step;
            self.close_shelf_card(false);
            // What took the front meanwhile keeps it; where nothing has it,
            // the app that had it does again.
            if !matches!(foreground(), Foreground::Window(_)) {
                if by_step { give_front_exactly(return_to) } else { self.give_front_back(return_to); }
            }
            eprintln!("hexway: the shelf could not take the focus, so it stays closed");
            return;
        }
        self.draw_notch_now();
        self.request_shelf_icons();
        self.look_at_shelf();
        self.read_shelf_again();
        self.refresh_window_lists();
    }

    /// Give the open card's window the front and the keyboard, the front to go
    /// back to `return_to`. Returns whether it has them.
    pub(super) fn bring_card_to_front(&mut self, return_to: Option<ForeignWindow>) -> bool {
        let Some(instance) = self.shelf.notch.as_ref() else {
            return false;
        };
        self.shelf.return_to = return_to;
        instance.handle.set_activatable(true);
        instance.window.show_activated();
        instance.handle.take_keyboard_focus();
        let in_front = instance.handle.is_foreground();
        // Coming to the front put it over its bar.
        self.keep_notch_under_its_bar();
        in_front
    }

    /// Close the card. With `give_back`, the front goes back to the app that
    /// had it, when the card still has it.
    pub(in crate::app::state) fn close_shelf_card(&mut self, give_back: bool) {
        if !self.shelf_card_open() || self.shelf_dialog_up() {
            return;
        }
        let Some(instance) = self.shelf.notch.as_mut() else {
            return;
        };
        instance.notch.fold(Instant::now());
        let handle = instance.handle;
        let return_to = self.shelf.return_to.take();
        let by_step = std::mem::take(&mut self.shelf.by_step);
        self.shelf.unfocused = false;
        self.shelf.endings.forget();
        self.shelf.close_notice();
        self.clear_away_copies();
        if give_back && handle.is_foreground() {
            if by_step { give_front_exactly(return_to) } else { self.give_front_back(return_to); }
        }
        handle.set_activatable(false);
        self.draw_notch_now();
        self.refresh_window_lists();
    }

    /// Give the front to `return_to`, or to the app in front last without it.
    fn give_front_back(&self, return_to: Option<ForeignWindow>) {
        match return_to.filter(|window| window.is_alive()) {
            Some(window) => return_focus(window),
            None => self.focus_back_to_app(),
        }
    }

    /// The notch's window came to the front, or something else did: a card
    /// that is no longer in front closes, and one that came back stands under
    /// its bar again. One a drop opened never was in front.
    pub(in crate::app::state) fn on_shelf_activation(&mut self) {
        let in_front = self.shelf.notch.as_ref().is_some_and(|instance| instance.handle.is_foreground());
        if in_front {
            self.keep_notch_under_its_bar();
        } else if !self.shelf.unfocused {
            self.close_shelf_card(false);
        }
    }

    /// The bars `covered` stepped aside for a fullscreen app: the card goes
    /// with its bar.
    pub(in crate::app::state) fn close_covered_shelf(&mut self, covered: &[WindowHandle]) {
        if self.shelf.notch.as_ref().is_some_and(|instance| covered.contains(&instance.bar)) {
            self.close_shelf_card(false);
        }
    }

    /// The pointer did `event` on the open card.
    pub(super) fn on_card_mouse(&mut self, event: MouseEvent) {
        let Some(instance) = self.shelf.notch.as_mut() else {
            return;
        };
        if let MouseEvent::Pressed { button: MouseButton::Left, .. } = event {
            instance.notch.follow_drag_distance(instance.drag_distance());
        }
        let local = |position| instance.surface.to_bar_local(position);
        let pointer = match event {
            MouseEvent::Moved { position } => CardPointer::Moved(local(position)),
            MouseEvent::Exited | MouseEvent::CaptureLost => CardPointer::Left,
            MouseEvent::Pressed { button: MouseButton::Left, position, .. } => CardPointer::Pressed(local(position)),
            MouseEvent::Released { button: MouseButton::Left, position, .. } => CardPointer::Released(local(position)),
            MouseEvent::Wheel { delta, .. } => CardPointer::Wheel(delta as f32 / WHEEL_NOTCH),
            MouseEvent::Pressed { .. } | MouseEvent::Released { .. } => return,
        };
        let outcome = instance.notch.card_pointer(pointer);
        self.follow_unfocused_card(event);
        if matches!(pointer, CardPointer::Released(_) | CardPointer::Left) {
            self.forget_shelf_drag();
        }
        self.act_on_card_outcome(outcome);
    }

    /// A key reached the notch's window. Returns whether `window` is it.
    pub(in crate::app::state) fn on_shelf_key(&mut self, window: WindowHandle, event: KeyEvent) -> bool {
        let Some(instance) = self.shelf.notch.as_mut().filter(|instance| instance.handle == window) else {
            return false;
        };
        if let Some(key) = card_key(event, typed_key_is_held()) {
            let outcome = instance.notch.card_key(key);
            self.act_on_card_outcome(outcome);
        }
        true
    }

    fn act_on_card_outcome(&mut self, outcome: CardOutcome) {
        if outcome.redraw {
            self.draw_notch_now();
            self.follow_shelf_run();
        }
        let Some(act) = outcome.act else {
            return;
        };
        // A file that waits to open gives way to whatever else is asked.
        self.shelf.endings.forget();
        match act {
            CardAct::Close => self.close_shelf_card(true),
            CardAct::Open(index) => self.open_from_shelf(index),
            CardAct::Add => self.pick_shelf_files(),
            CardAct::Paste => self.paste_on_shelf(),
            CardAct::Remove(index) => {
                if let Some(path) = self.shelf.path_at(index) {
                    self.take_off_shelf(vec![path], Notice::Removed);
                }
            }
            CardAct::Clear => {
                let shown = self.shelf.paths();
                self.take_off_shelf(shown, Notice::Cleared);
            }
            CardAct::Undo => self.undo_on_shelf(),
            CardAct::Drag(index) => self.ask_to_drag(index),
        }
    }
}
