//! Input for the status window: its pointer events, in its own DIPs, and the
//! keys it takes while it has the focus, folded into the panel and acted on;
//! and the panel losing activation to something else, which closes it with
//! the focus left where that click put it. Its presses and releases, a
//! dismissal by its own input and each loss of activation are lines of the
//! click trace.

// -- Crate Imports --
use super::super::AppState;
use crate::platform::{Key, KeyEvent, MouseButton, MouseEvent, PhysicalPoint, trace_click};
use crate::render::{DpiScale, LogicalPoint};
use crate::ui::{PanelKey, PanelOutcome, PanelPointer, StatusPanel};

impl AppState {
    /// A pointer event reached the status window.
    pub(in crate::app::state) fn on_status_mouse_input(&mut self, event: MouseEvent) {
        if matches!(event, MouseEvent::Pressed { .. } | MouseEvent::Released { .. }) {
            trace_click(|| format!("status {event:?}, panel (kind, shown, held) {:?}", self.panel_traced()));
        }
        if !self.status_flyout.visible {
            return;
        }
        let scale = DpiScale::from_dots_per_inch(self.status_flyout.handle.dpi());
        let local = |position: PhysicalPoint| LogicalPoint {
            x: scale.physical_to_logical(position.x),
            y: scale.physical_to_logical(position.y),
        };
        if self.tray_panel_open() && self.on_face_drag(event, &local) {
            if self.status_flyout.visible {
                self.place_and_draw_status();
            }
            return;
        }
        if let Some(outcome) = self.tray_face_mouse(event, &local) {
            self.act_on_panel_outcome(outcome);
            return;
        }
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
            MouseEvent::Released {
                button: MouseButton::Right,
                position,
                ..
            } => PanelPointer::Menu(local(position)),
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
        self.refresh_board(false);
        if self.tray_panel_open() || self.history_panel_open() {
            self.follow_face_card_hover(matches!(pointer, PanelPointer::Pressed(_)));
        }
    }

    /// A key reached the status window.
    pub(in crate::app::state) fn on_status_key(&mut self, event: KeyEvent) {
        if let Some(outcome) = self.tray_face_key(event) {
            self.act_on_panel_outcome(outcome);
            return;
        }
        if self.board_shown() {
            return self.on_board_key(event);
        }
        let KeyEvent::Pressed { key, modifiers, repeat } = event else {
            return;
        };
        // Holding Enter or Ctrl+C must not open or copy again and again.
        if repeat && matches!(key, Key::Enter | Key::Letter('C')) && self.history_panel_open() {
            return;
        }
        let shift = modifiers.shift;
        let key = match key {
            Key::ArrowLeft => PanelKey::Left,
            Key::ArrowRight => PanelKey::Right,
            Key::ArrowUp => PanelKey::Up,
            Key::ArrowDown => PanelKey::Down,
            Key::PageUp => PanelKey::PageUp,
            Key::PageDown => PanelKey::PageDown,
            Key::Home => PanelKey::Home,
            Key::End => PanelKey::End,
            Key::Enter => PanelKey::Enter,
            Key::Space => PanelKey::Space,
            Key::Tab => PanelKey::Tab { back: shift },
            Key::Escape => PanelKey::Escape,
            Key::Letter('C') if modifiers.control && !modifiers.alt && !shift && self.history_panel_open() => PanelKey::Copy,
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
    pub(in crate::app::state) fn act_on_panel_outcome(&mut self, outcome: PanelOutcome) {
        if outcome.dismiss {
            // What opens a window of its own keeps the focus the click gave it.
            let opens = outcome.action.is_some();
            trace_click(|| format!("status panel dismissed by its own input, an action follows: {opens}"));
            self.close_status_flyout(!opens);
            if let Some(action) = outcome.action {
                self.run_panel_action(action);
            }
            return;
        }
        let wanted = match self.status_flyout.panel.as_ref() {
            Some(StatusPanel::Calendar(panel)) => panel.wanted_range(),
            _ => None,
        };
        self.want_browse(wanted);
        if let Some(action) = outcome.action {
            self.run_panel_action(action);
        }
        if outcome.redraw && self.status_flyout.visible {
            self.place_and_draw_status();
        }
    }

    /// The status window lost activation to something else: it closes and
    /// the focus stays where that click put it, unless the hidden icons' face
    /// is held open for the menu of the app it handed a gesture to.
    pub(in crate::app::state) fn on_status_deactivated(&mut self) {
        let held = self.face_held_for_menu();
        let closes = !held && self.status_flyout.visible && !self.status_flyout.handle.is_foreground();
        trace_click(|| format!("status deactivated, panel (kind, shown, held) {:?}: closes {closes}", self.panel_traced()));
        if closes {
            self.close_status_flyout(false);
        }
    }
}
