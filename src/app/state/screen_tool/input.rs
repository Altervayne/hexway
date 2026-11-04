//! The overlays' input. A press on the bar or its hint is the bar's, and a
//! click on one of its controls changes the tool; everything else goes to
//! the session, which folds it into an intent, and the tool folds that into
//! what to draw or copy. The bar jumps to a screen the pointer enters with
//! nothing held. Keys: Esc, Enter or Ctrl+C to copy what is held, Tab and
//! the top row's first three keys for the modes, S for snapping, and the
//! arrows to move the pointer a pixel, ten with Shift.

// -- Crate Imports --
use super::super::AppState;
use crate::platform::{
    Key, KeyEvent, KeyModifiers, MouseButton, MouseEvent, PhysicalPoint, WindowHandle, cursor_position, modifiers_held,
    mouse_button_held, set_cursor_position,
};
use crate::screen_tools::{Intent, Mode, Modifiers, Phase, SessionInput, SpanAction, VirtualPoint};
use crate::ui::SpanControl;
use crate::ui::copy::{Phrase, SPAN_COPIED};

/// What a mouse event on an overlay comes to, once the bar had its say.
enum Heard {
    Session(SessionInput),
    Control(SpanControl),
    Redraw,
    Nothing,
}

impl AppState {
    /// A pointer event on the overlay `window`.
    pub(in crate::app::state) fn on_overlay_mouse(&mut self, window: WindowHandle, event: MouseEvent) {
        let Some(index) = self.overlay_index(window) else {
            return;
        };
        if self.overlay_rescaled(index) {
            return;
        }
        let Some(session) = self.screen_tool.session.as_mut() else {
            return;
        };
        let held = mouse_button_held();
        if matches!(event, MouseEvent::Moved { .. }) && !held && session.bar_on != index {
            let left = std::mem::replace(&mut session.bar_on, index);
            self.invalidate_overlays_at(&[Some(left), Some(index)]);
        }
        let Some(instance) = self.screen_tool.session.as_mut().and_then(|session| session.overlays.get_mut(index)) else {
            return;
        };
        let heard = match event {
            MouseEvent::Moved { position } => {
                if instance.overlay.hover(Some(instance.surface.to_bar_local(position))) {
                    instance.handle.invalidate_all();
                }
                Heard::Session(SessionInput::Moved { point: instance.desktop_point(position), buttons_held: held })
            }
            MouseEvent::Exited if instance.overlay.hover(None) => Heard::Redraw,
            MouseEvent::Pressed { button: MouseButton::Left, position, modifiers, .. } => {
                let point = instance.desktop_point(position);
                match instance.overlay.press(instance.surface.to_bar_local(position)) {
                    true => Heard::Redraw,
                    false => Heard::Session(SessionInput::Pressed { point, shift: modifiers.shift }),
                }
            }
            MouseEvent::Pressed { button: MouseButton::Right, .. } => Heard::Session(SessionInput::RightClicked),
            MouseEvent::Released { button: MouseButton::Left, position, .. } if instance.overlay.holds_press() => {
                instance.handle.invalidate_all();
                instance.overlay.release(instance.surface.to_bar_local(position)).map_or(Heard::Nothing, Heard::Control)
            }
            MouseEvent::Released { button: MouseButton::Left, position, .. } => {
                Heard::Session(SessionInput::Released { point: instance.desktop_point(position), buttons_held: held })
            }
            _ => Heard::Nothing,
        };
        match heard {
            Heard::Session(input) => self.feed_session(input),
            Heard::Control(control) => self.on_span_control(control),
            Heard::Redraw => window.invalidate_all(),
            Heard::Nothing => {}
        }
    }

    /// A key on an overlay.
    pub(in crate::app::state) fn on_overlay_key(&mut self, event: KeyEvent) {
        let next = self.screen_tool.session.as_ref().map(|session| session.tool.next_mode());
        match event {
            KeyEvent::Pressed { key: Key::Escape, .. } => self.feed_session(SessionInput::Escape),
            KeyEvent::Pressed { key: Key::Enter, .. } => self.copy_held_measurement(),
            KeyEvent::Pressed { key: Key::Letter('C'), modifiers: KeyModifiers { control: true, .. }, .. } => {
                self.copy_held_measurement();
            }
            KeyEvent::Pressed { key: Key::Tab, .. } => {
                next.into_iter().for_each(|mode| self.on_span_control(SpanControl::Mode(mode)));
            }
            // The top row's keys by their place, whatever the layout types.
            KeyEvent::Pressed { key: Key::Digit(digit @ 1..=3), .. } => {
                let mode = Mode::ALL[usize::from(digit - 1)];
                self.on_span_control(SpanControl::Mode(mode));
            }
            KeyEvent::Pressed { key, modifiers, .. } => self.nudge_pointer(key, modifiers),
            KeyEvent::Character('s' | 'S') => self.on_span_control(SpanControl::Snap),
            _ => {}
        }
    }

    /// Fold `input` into the session, and what it meant into the tool. Only
    /// the overlays whose drawing changed draw again: the ones the marks
    /// were and are on, and the bar's, whose hint follows the tool and which
    /// hides during a drag.
    pub(super) fn feed_session(&mut self, input: SessionInput) {
        let keys = modifiers_held();
        let modifiers = Modifiers { shift: keys.shift, control: keys.control };
        let marked_before = self.marked_overlay();
        let Some(session) = self.screen_tool.session.as_mut() else {
            return;
        };
        let was_dragging = matches!(session.state.phase(), Phase::Dragging { .. });
        let intent = session.state.handle(input);
        if let Intent::Close(reason) = intent {
            return self.end_screen_tool(reason);
        }
        let action = session.tool.on_intent(intent, modifiers, &session.frames);
        let dragging = matches!(session.state.phase(), Phase::Dragging { .. });
        let bar = Some(session.bar_on);
        match action {
            SpanAction::Copy { text, close } => self.copy_measurement(text, close),
            SpanAction::Redraw => self.invalidate_overlays_at(&[marked_before, self.marked_overlay(), bar]),
            SpanAction::Nothing if dragging != was_dragging => self.invalidate_overlays_at(&[bar]),
            SpanAction::Nothing => {}
        }
    }

    /// A click on the bar's control, or its key.
    fn on_span_control(&mut self, control: SpanControl) {
        let Some(session) = self.screen_tool.session.as_mut() else {
            return;
        };
        match control {
            SpanControl::Mode(mode) => {
                session.tool.set_mode(mode, &session.frames);
            }
            SpanControl::Snap => session.tool.toggle_snapping(),
            SpanControl::Unit(unit) => {
                session.tool.set_unit(unit);
            }
            SpanControl::Close => return self.feed_session(SessionInput::CloseButton),
        }
        self.invalidate_overlays();
    }

    /// Enter or Ctrl+C: copy what is held, and close.
    fn copy_held_measurement(&mut self) {
        let text = self.screen_tool.session.as_ref().and_then(|session| session.tool.copied_text());
        if let Some(text) = text {
            self.copy_measurement(text, true);
        }
    }

    /// Put `text` on the clipboard; when `close`, the session ends and the
    /// run chip says what was copied.
    fn copy_measurement(&mut self, text: String, close: bool) {
        self.copy_to_clipboard(self.host.handle(), text.clone());
        if !close {
            return self.invalidate_overlays();
        }
        self.feed_session(SessionInput::Finished);
        self.say_screen_tool_line(Phrase::new(SPAN_COPIED).with("value", text));
    }

    /// An arrow moves the pointer one pixel, ten with Shift, on the screen
    /// it is on; the move it makes is heard as any other.
    fn nudge_pointer(&mut self, key: Key, modifiers: KeyModifiers) {
        let step = if modifiers.shift { 10 } else { 1 };
        let (across, down) = match key {
            Key::ArrowLeft => (-step, 0),
            Key::ArrowRight => (step, 0),
            Key::ArrowUp => (0, -step),
            Key::ArrowDown => (0, step),
            _ => return,
        };
        let (Some(at), Some(session)) = (cursor_position(), self.screen_tool.session.as_ref()) else {
            return;
        };
        let point = VirtualPoint { x: at.x, y: at.y };
        let mut screens = session.overlays.iter().map(|overlay| overlay.screen());
        let Some(screen) = screens.find(|screen| screen.contains(point)) else {
            return;
        };
        let x = (at.x + across).clamp(screen.left, screen.right - 1);
        let y = (at.y + down).clamp(screen.top, screen.bottom - 1);
        if !set_cursor_position(PhysicalPoint { x, y }) {
            eprintln!("hexway: Windows did not let the pointer move");
        }
    }
}
