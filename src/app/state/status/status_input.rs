//! Input for the status window: its pointer events, in its own DIPs, and the
//! keys it takes while it has the focus, folded into the panel and acted on;
//! and the panel losing activation to something else, which closes it with
//! the focus left where that click put it.

// -- Crate Imports --
use super::super::AppState;
use crate::platform::{Key, KeyEvent, MouseButton, MouseEvent, PhysicalPoint};
use crate::render::{DpiScale, LogicalPoint};
use crate::ui::{CalendarPanel, Page, PanelAction, PanelKey, PanelOutcome, PanelPointer};

impl AppState {
    /// A pointer event reached the status window.
    pub(in crate::app::state) fn on_status_mouse_input(&mut self, event: MouseEvent) {
        if !self.status_flyout.visible {
            return;
        }
        let scale = DpiScale::from_dots_per_inch(self.status_flyout.handle.dpi());
        let local = |position: PhysicalPoint| LogicalPoint {
            x: scale.physical_to_logical(position.x),
            y: scale.physical_to_logical(position.y),
        };
        let pointer = match event {
            MouseEvent::Moved { position } => PanelPointer::Moved(local(position)),
            MouseEvent::Exited | MouseEvent::CaptureLost => PanelPointer::Exited,
            MouseEvent::Pressed {
                button: MouseButton::Left,
                position,
                ..
            } => PanelPointer::Pressed(local(position)),
            MouseEvent::Released {
                button: MouseButton::Left,
                position,
                ..
            } => PanelPointer::Released(local(position)),
            MouseEvent::Wheel { position, delta, .. } => PanelPointer::Wheel {
                position: local(position),
                delta,
            },
            _ => return,
        };
        let Some(panel) = self.status_flyout.panel.as_mut() else {
            return;
        };
        let outcome = panel.on_pointer(pointer);
        self.act_on_panel_outcome(outcome);
    }

    /// A key reached the status window.
    pub(in crate::app::state) fn on_status_key(&mut self, event: KeyEvent) {
        let KeyEvent::Pressed { key, modifiers, .. } = event else {
            return;
        };
        let shift = modifiers.shift;
        let key = match key {
            Key::ArrowLeft => PanelKey::Left,
            Key::ArrowRight => PanelKey::Right,
            Key::ArrowUp => PanelKey::Up,
            Key::ArrowDown => PanelKey::Down,
            Key::PageUp => PanelKey::PageUp,
            Key::PageDown => PanelKey::PageDown,
            Key::Home => PanelKey::Home,
            Key::Enter => PanelKey::Enter,
            Key::Space => PanelKey::Space,
            Key::Tab => PanelKey::Tab { back: shift },
            Key::Escape => PanelKey::Escape,
            _ => return,
        };
        let Some(panel) = self.status_flyout.panel.as_mut() else {
            return;
        };
        let outcome = panel.on_key(key);
        self.act_on_panel_outcome(outcome);
    }

    /// Act on what the panel did with an input: repaint, close, or close and
    /// open what it asked for, so the window that opens gets the foreground;
    /// a month browsed past the agenda asks for its range.
    fn act_on_panel_outcome(&mut self, outcome: PanelOutcome) {
        if outcome.dismiss {
            let opens_settings = outcome.action == Some(PanelAction::OpenCalendarSettings);
            self.close_status_flyout(!opens_settings);
            if opens_settings {
                self.open_settings_on(Page::Calendar);
            }
            return;
        }
        let wanted = self.status_flyout.panel.as_ref().and_then(CalendarPanel::wanted_range);
        self.want_browse(wanted);
        if outcome.redraw {
            self.place_and_draw_status();
        }
    }

    /// The status window lost activation to something else: it closes and
    /// the focus stays where that click put it.
    pub(in crate::app::state) fn on_status_deactivated(&mut self) {
        if self.status_flyout.visible && !self.status_flyout.handle.is_foreground() {
            self.close_status_flyout(false);
        }
    }
}
