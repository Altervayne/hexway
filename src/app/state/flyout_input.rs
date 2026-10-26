//! Input for the window list surface: its pointer events, in its own DIPs, and
//! the keys it takes while it has the focus, folded into the surface and acted
//! on; its submenu's window's pointer events go to the submenu. The pointer
//! over a preview keeps it up; leaving it starts its hide.

// -- Crate Imports --
use super::AppState;
use super::start_input::PasteTarget;
use super::timers::FLYOUT_DEADLINE_TIMER;
use crate::app::input_words::{key_modifiers, start_key};
use crate::platform::{Key, KeyEvent, MouseButton, MouseEvent, WindowHandle, shift_held};
use crate::render::{DpiScale, LogicalPoint};
use crate::ui::{FlyoutChoice, FlyoutKey, FlyoutOutcome, FlyoutPointer, WindowFlyout};

impl AppState {
    /// A pointer event reached the surface's `window`, or its submenu's.
    pub(super) fn on_flyout_mouse_input(&mut self, window: WindowHandle, event: MouseEvent) {
        if window != self.flyout.handle {
            self.on_submenu_mouse_input(event);
            return;
        }
        if !self.flyout.visible {
            return;
        }
        let scale = DpiScale::from_dots_per_inch(self.flyout.handle.dpi());
        let local = |position: crate::platform::PhysicalPoint| LogicalPoint {
            x: scale.physical_to_logical(position.x),
            y: scale.physical_to_logical(position.y),
        };
        match event {
            MouseEvent::Moved { .. } if !self.flyout.preview.pointer_inside => {
                self.note_preview_pointer(true);
            }
            MouseEvent::Exited => self.note_preview_pointer(false),
            _ => {}
        }
        let shift = match event {
            MouseEvent::Pressed { modifiers, .. } | MouseEvent::Released { modifiers, .. } => Some(modifiers.shift),
            _ => None,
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
        match pointer {
            FlyoutPointer::Moved(point) => self.note_menu_hover(Some(point)),
            FlyoutPointer::Exited => self.note_menu_hover(None),
            FlyoutPointer::Pressed(_) => self.flyout.submenu.by_keyboard = false,
            _ => {}
        }
        let Some(flyout) = &mut self.flyout.flyout else {
            return;
        };
        if let Some(shift) = shift {
            flyout.set_shift(shift);
        }
        let outcome = flyout.on_pointer(pointer);
        self.follow_toolbar_card(matches!(pointer, FlyoutPointer::Pressed(_)));
        self.act_on_flyout_outcome(outcome);
    }

    /// A key reached the surface.
    pub(super) fn on_flyout_key(&mut self, event: KeyEvent) {
        // The key's own Shift: a command key carries it, a character reads it.
        let shift = match event {
            KeyEvent::Pressed { modifiers, .. } => modifiers.shift,
            _ => shift_held(),
        };
        let key = match event {
            KeyEvent::Pressed { key, repeat, modifiers } => match key {
                Key::ArrowUp => FlyoutKey::Up,
                Key::ArrowDown => FlyoutKey::Down,
                Key::Enter => FlyoutKey::Enter { repeat },
                Key::Escape => FlyoutKey::Escape,
                _ => match start_key(key, modifiers) {
                    Some(field_key) => FlyoutKey::Field {
                        key: field_key,
                        modifiers: key_modifiers(modifiers),
                    },
                    None => return,
                },
            },
            KeyEvent::Released { key: Key::Enter } => FlyoutKey::EnterReleased,
            KeyEvent::Character(character) => FlyoutKey::Character(character),
            _ => return,
        };
        self.flyout.submenu.by_keyboard = true;
        let Some(flyout) = &mut self.flyout.flyout else {
            return;
        };
        flyout.set_shift(shift);
        let outcome = flyout.on_key(key);
        self.act_on_flyout_outcome(outcome);
    }

    /// Act on what the surface did with an input: copy or paste for its name
    /// field, repaint, wake for a confirm, close, or run a choice.
    pub(super) fn act_on_flyout_outcome(&mut self, outcome: FlyoutOutcome) {
        let owner = self.flyout.handle;
        if let Some(text) = self.flyout.flyout.as_mut().and_then(WindowFlyout::take_copied) {
            self.copy_to_clipboard(owner, text);
        }
        if outcome.paste {
            self.paste_from_clipboard(owner, PasteTarget::Flyout);
        }
        if let Some(deadline) = outcome.deadline {
            let wait = deadline.saturating_duration_since(std::time::Instant::now());
            let _ = self
                .host
                .handle()
                .start_interval_timer(FLYOUT_DEADLINE_TIMER, wait);
        }
        if outcome.dismiss {
            self.close_flyout(true);
            return;
        }
        if let Some(choice) = outcome.choice {
            let quick_link = matches!(choice, FlyoutChoice::Action(action) if self.run_quick_link_choice(action, outcome.shift));
            if !quick_link {
                self.on_flyout_choice(choice);
            }
            return;
        }
        if outcome.redraw {
            self.place_and_draw_flyout();
        }
    }

    /// A confirm armed: show it.
    pub(super) fn on_flyout_deadline(&mut self) {
        self.host.handle().stop_timer(FLYOUT_DEADLINE_TIMER);
        if self.flyout.visible {
            self.place_and_draw_flyout();
        }
    }

    /// The surface lost activation to something else: it closes and the
    /// focus stays where that click put it.
    pub(super) fn on_flyout_deactivated(&mut self) {
        let held = self
            .flyout
            .flyout
            .as_ref()
            .is_some_and(WindowFlyout::is_held);
        if self.flyout.visible && held && !self.flyout.handle.is_foreground() {
            self.close_flyout(false);
        }
    }
}
