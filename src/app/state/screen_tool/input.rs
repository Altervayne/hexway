//! The overlays' input. A press on the bar or its hint is the bar's, and a
//! click on one of its controls changes the tool; everything else goes to
//! the session, which folds it into an intent, and the tool folds that into
//! what to draw, copy or pick. The bar jumps to a screen the pointer enters
//! with nothing held. What a key asks is `key_actions`'s; this does it. The
//! wheel and the zoom keys step the loupe. Hexpick's picks are in
//! `pick_input`.

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::{ActiveTool, ToolKind};
use super::closing::hurries_close;
use super::key_actions::{KeyAction, key_action};
use super::snap_input::wheel_steps_in;
use crate::platform::{
    Key, KeyEvent, KeyModifiers, MouseButton, MouseEvent, PhysicalPoint, WindowHandle, cursor_position, modifiers_held,
    mouse_button_held, set_cursor_position, space_held,
};
use crate::screen_tools::{
    Desk, Held, Intent, Modifiers, PickAction, Phase, Pixel, SessionInput, SnapAction, SpanAction, VirtualPoint,
};
use crate::ui::{BarControl, SpanControl, pick_control, span_control};

/// What a mouse event on an overlay comes to, once the bar had its say.
enum Heard {
    Session(SessionInput),
    Control(BarControl),
    /// The wheel turned, away from the person when positive.
    Wheel(i32),
    Redraw,
    Nothing,
}

/// What the tool made of an intent.
enum Followed {
    Nothing,
    Redraw,
    Copy { text: String, close: bool },
    Picked { colour: Pixel, at: VirtualPoint, close: bool },
    Snap(SnapAction),
}

impl AppState {
    /// A pointer event on the overlay `window`.
    pub(in crate::app::state) fn on_overlay_mouse(&mut self, window: WindowHandle, event: MouseEvent) {
        let Some(index) = self.overlay_index(window) else {
            return;
        };
        if hurries_close(&event) && self.hurry_close_on_key() {
            return;
        }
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
                if instance.bar.hover(Some(instance.surface.to_bar_local(position))) {
                    instance.handle.invalidate_all();
                }
                Heard::Session(SessionInput::Moved { point: instance.desktop_point(position), buttons_held: held })
            }
            MouseEvent::Exited if instance.bar.hover(None) => Heard::Redraw,
            MouseEvent::Pressed { button: MouseButton::Left, position, modifiers, .. } => {
                let point = instance.desktop_point(position);
                match instance.bar.press(instance.surface.to_bar_local(position)) {
                    true => Heard::Redraw,
                    false => Heard::Session(SessionInput::Pressed { point, shift: modifiers.shift }),
                }
            }
            MouseEvent::Pressed { button: MouseButton::Right, .. } => Heard::Session(SessionInput::RightClicked),
            MouseEvent::Released { button: MouseButton::Left, position, .. } if instance.bar.holds_press() => {
                instance.handle.invalidate_all();
                instance.bar.release(instance.surface.to_bar_local(position)).map_or(Heard::Nothing, Heard::Control)
            }
            MouseEvent::Released { button: MouseButton::Left, position, .. } => {
                Heard::Session(SessionInput::Released { point: instance.desktop_point(position), buttons_held: held })
            }
            MouseEvent::Wheel { delta, .. } => Heard::Wheel(delta),
            _ => Heard::Nothing,
        };
        let touched = matches!(event, MouseEvent::Pressed { .. } | MouseEvent::Released { .. });
        self.follow_overlay_tip(index, touched);
        let snap = self.screen_tool.session.as_ref().is_some_and(|session| session.tool.kind() == ToolKind::Snap);
        match heard {
            Heard::Session(input) => self.feed_session(input),
            Heard::Control(control) => self.on_bar_control(control),
            Heard::Wheel(delta) if snap => self.step_snap_level(wheel_steps_in(delta)),
            Heard::Wheel(delta) => self.step_loupe(delta > 0),
            Heard::Redraw => window.invalidate_all(),
            Heard::Nothing => {}
        }
    }

    /// A key on an overlay.
    pub(in crate::app::state) fn on_overlay_key(&mut self, event: KeyEvent) {
        if self.hurry_close_on_key() {
            return;
        }
        let Some(kind) = self.screen_tool.session.as_ref().map(|session| session.tool.kind()) else {
            return;
        };
        if kind == ToolKind::Snap && self.on_countdown_field_key(event) {
            return;
        }
        let Some(action) = key_action(event, kind) else {
            return;
        };
        match action {
            KeyAction::Cancel => self.feed_session(SessionInput::Escape),
            KeyAction::Nudge(key, modifiers) => self.nudge_pointer(key, modifiers),
            KeyAction::ZoomIn => self.step_loupe(true),
            KeyAction::ZoomOut => self.step_loupe(false),
            KeyAction::Copy => self.copy_held_measurement(),
            KeyAction::NextMode => {
                let next = match self.screen_tool.session.as_ref().map(|session| &session.tool) {
                    Some(ActiveTool::Span(tool)) => Some(tool.next_mode()),
                    _ => None,
                };
                next.into_iter().for_each(|mode| self.on_span_control(SpanControl::Mode(mode)));
            }
            KeyAction::Mode(mode) => self.on_span_control(SpanControl::Mode(mode)),
            KeyAction::Snap => self.on_span_control(SpanControl::Snap),
            KeyAction::Loupe => self.on_span_control(SpanControl::Loupe),
            KeyAction::Pick => self.pick_under_pointer(),
            KeyAction::Refresh => self.request_refreeze(),
            KeyAction::Capture(key) => self.on_snap_key(key),
        }
    }

    /// Fold `input` into the session, and what it meant into the tool. Only
    /// the overlays whose drawing changed draw again: the ones the marks
    /// and the loupe were and are on, and the bar's, whose hint follows the
    /// tool and which hides during a drag.
    pub(super) fn feed_session(&mut self, input: SessionInput) {
        if self.hurry_close(input) || self.snap_lets_go(input) {
            return;
        }
        let keys = modifiers_held();
        let modifiers = Modifiers { shift: keys.shift, control: keys.control };
        let before = (self.marked_overlay(), self.loupe_overlay());
        let Some(session) = self.screen_tool.session.as_mut() else {
            return;
        };
        let moved_pointer = match input {
            SessionInput::Moved { point, .. }
            | SessionInput::Pressed { point, .. }
            | SessionInput::Released { point, .. } => session.pointer.replace(point) != Some(point),
            _ => false,
        };
        let was_dragging = matches!(session.state.phase(), Phase::Dragging { .. });
        let intent = session.state.handle(input);
        if let Intent::Close(reason) = intent {
            return self.close_screen_tool(reason);
        }
        let followed = match &mut session.tool {
            ActiveTool::Span(tool) => match tool.on_intent(intent, modifiers, &session.frames) {
                SpanAction::Nothing => Followed::Nothing,
                SpanAction::Redraw => Followed::Redraw,
                SpanAction::Copy { text, close } => Followed::Copy { text, close },
            },
            ActiveTool::Pick(tool) => match tool.on_intent(intent, &session.frames) {
                PickAction::Nothing => Followed::Nothing,
                PickAction::Redraw => Followed::Redraw,
                PickAction::Picked { colour, at, close } => Followed::Picked { colour, at, close },
            },
            ActiveTool::Snap(tool) => {
                let desk = Desk { frames: &session.frames, windows: &session.windows, boxes: session.boxes.indexes() };
                let held = Held { control: keys.control, space: space_held() };
                match tool.on_intent(intent, held, desk) {
                    SnapAction::Nothing => Followed::Nothing,
                    action => Followed::Snap(action),
                }
            }
        };
        let dragging = matches!(session.state.phase(), Phase::Dragging { .. });
        let bar = Some(session.bar_on);
        let loupe_follows = moved_pointer && session.loupe.shown();
        let after = (self.marked_overlay(), self.loupe_overlay());
        if moved_pointer {
            self.rest_snap_pointer();
        }
        match followed {
            Followed::Copy { text, close } => self.copy_measurement(text, close),
            Followed::Picked { colour, at, close } => self.commit_pick(colour, at, close),
            Followed::Snap(action) => self.act_on_snap(action),
            Followed::Redraw => self.invalidate_overlays_at(&[before.0, after.0, before.1, after.1, bar]),
            Followed::Nothing if loupe_follows => self.invalidate_overlays_at(&[before.1, after.1]),
            Followed::Nothing if dragging != was_dragging => self.invalidate_overlays_at(&[bar]),
            Followed::Nothing => {}
        }
    }

    /// A click on one of the bar's controls.
    fn on_bar_control(&mut self, control: BarControl) {
        match self.screen_tool.session.as_ref().map(|session| session.tool.kind()) {
            Some(ToolKind::Span) => span_control(control).into_iter().for_each(|control| self.on_span_control(control)),
            Some(ToolKind::Pick) => {
                let chip = self.screen_tool.session.as_ref().is_some_and(|session| session.kept.is_some());
                pick_control(control, chip).into_iter().for_each(|control| self.on_pick_control(control));
            }
            Some(ToolKind::Snap) => self.on_snap_bar_control(control),
            None => {}
        }
    }

    /// A click on Hexspan's bar's control, or its key.
    fn on_span_control(&mut self, control: SpanControl) {
        let Some(session) = self.screen_tool.session.as_mut() else {
            return;
        };
        let ActiveTool::Span(tool) = &mut session.tool else {
            return;
        };
        match control {
            SpanControl::Mode(mode) => {
                tool.set_mode(mode, &session.frames);
            }
            SpanControl::Snap => tool.toggle_snapping(),
            SpanControl::Unit(unit) => {
                tool.set_unit(unit);
            }
            SpanControl::Loupe => session.loupe.toggle(),
            SpanControl::Close | SpanControl::AllKeys => return self.leave_by_bar(control == SpanControl::AllKeys),
        }
        self.invalidate_overlays();
    }

    /// The wheel or a zoom key: the loupe's cells step larger or smaller,
    /// while it shows.
    pub(super) fn step_loupe(&mut self, larger: bool) {
        let Some(session) = self.screen_tool.session.as_mut() else {
            return;
        };
        if session.loupe.shown() && session.loupe.step(larger) {
            let on = self.loupe_overlay();
            self.invalidate_overlays_at(&[on]);
        }
    }

    /// Enter or Ctrl+C: copy what is held, and close.
    fn copy_held_measurement(&mut self) {
        let text = match self.screen_tool.session.as_ref().map(|session| &session.tool) {
            Some(ActiveTool::Span(tool)) => tool.copied_text(),
            _ => None,
        };
        if let Some(text) = text {
            self.copy_measurement(text, true);
        }
    }

    /// Put `text` on the clipboard; when `close`, the session ends and the
    /// run chip then says what was copied.
    fn copy_measurement(&mut self, text: String, close: bool) {
        self.copy_to_clipboard(self.host.handle(), text.clone());
        if !close {
            return self.invalidate_overlays();
        }
        if let Some(session) = self.screen_tool.session.as_mut() {
            session.copied = Some(text);
        }
        self.feed_session(SessionInput::Finished);
    }

    /// An arrow moves the pointer one pixel, ten with Shift, on the screen
    /// it is on; the move it makes is heard as any other.
    pub(super) fn nudge_pointer(&mut self, key: Key, modifiers: KeyModifiers) {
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
