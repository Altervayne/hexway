//! Input for the window list surface: its pointer events, in its own DIPs, and
//! the keys it takes while it has the focus, folded into the surface and acted
//! on. The pointer over a preview keeps it up; leaving it starts its hide.

// -- Crate Imports --
use super::AppState;
use super::timers::FLYOUT_DEADLINE_TIMER;
use crate::platform::{Key, KeyEvent, MouseButton, MouseEvent};
use crate::render::{DpiScale, LogicalPoint};
use crate::ui::{FlyoutKey, FlyoutOutcome, FlyoutPointer, WindowFlyout};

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
        match event {
            MouseEvent::Moved { .. } if !self.flyout.preview.pointer_inside => {
                self.note_preview_pointer(true);
            }
            MouseEvent::Exited => self.note_preview_pointer(false),
            _ => {}
        }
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
        self.follow_toolbar_card(matches!(pointer, FlyoutPointer::Pressed(_)));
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
                Key::Backspace => FlyoutKey::Backspace,
                _ => return,
            },
            KeyEvent::Released { key: Key::Enter } => FlyoutKey::EnterReleased,
            KeyEvent::Character(character) => FlyoutKey::Character(character),
            _ => return,
        };
        let Some(flyout) = &mut self.flyout.flyout else {
            return;
        };
        let outcome = flyout.on_key(key);
        self.act_on_flyout_outcome(outcome);
    }

    /// Act on what the surface did with an input: repaint, wake for a
    /// confirm, close, or run a choice.
    pub(super) fn act_on_flyout_outcome(&mut self, outcome: FlyoutOutcome) {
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
            self.on_flyout_choice(choice);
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
