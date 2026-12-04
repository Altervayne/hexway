//! What reaches a Hexsnap editor from the pointer and the keys. The pointer
//! lights what it is over (the caption buttons, Undo and Redo, the rail's
//! cells, the strip's parts, Done and its menu, the zoom's cells and menu),
//! and a press and its release on the same place act: the chrome changes
//! itself, and a caption button asks the window for its command. Over the
//! canvas the wheel zooms with Ctrl and scrolls without, and a drag with the
//! middle button or with Space held pans; Ctrl with 0, 1, plus or minus sets
//! the zoom. A drag of a drawing tool makes a mark, and a drag with Select
//! armed an edit of the selection, each made in the document when the button
//! comes up. Esc closes a menu that is open, or drops a mark or a drag in the
//! making, or clears the selection, else closes the window, as Ctrl+W does,
//! each through the one close request. While the band asks before a close,
//! the pointer and the keys are its own, and its answer is carried out here:
//! Save writes what an open text box or a crop being drawn holds, Discard
//! closes without writing, Cancel keeps the window and stops a quit asking
//! of it. A recording being exported answers only Close, Cancel and its
//! question (`video`). The other keys are the editor's own (`keys`). An open text box
//! takes a press first and every key but the zoom's, and so does the custom
//! ink's popup, whose Pick from screen opens the pick (`pick`). The tail of
//! the input that confirmed the capture is held back first (`arrival`).

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::EditorInstance;
use super::caption::command_of;
use super::keys::{band_key, closes_window, editor_key};
use crate::platform::{
    Key, KeyEvent, MouseButton, MouseEvent, PhysicalPoint, SystemCommand, WindowHandle, double_click_rect, double_click_time,
    shift_held, space_held,
};
use crate::render::{DpiScale, LogicalPoint, MeasureContext};
use crate::screen_tools::{DoubleClick, VirtualPoint};
use crate::ui::{EditorOutcome, EditorTarget, ZoomKey};

/// One wheel notch, in the wheel's own units.
const WHEEL_NOTCH: f32 = 120.0;

impl EditorInstance {
    /// `position`, a client pixel, in the window's DIPs.
    pub(super) fn point_at(&self, position: PhysicalPoint) -> LogicalPoint {
        let (dpi, _) = self.surface.scale_and_size();
        let scale = DpiScale::from_dots_per_inch(dpi);
        LogicalPoint { x: scale.physical_to_logical(position.x), y: scale.physical_to_logical(position.y) }
    }

    /// The place the pointer is over, from the last frame.
    fn target_at(&self, position: PhysicalPoint) -> Option<EditorTarget> {
        self.view.target_at(self.point_at(position))
    }

    /// A pointer event while the band asks: its buttons alone light and
    /// press, measured with `measure`. Whether to redraw, and what a
    /// release on one answered.
    fn band_mouse(&mut self, event: MouseEvent, measure: &MeasureContext<'_>) -> (bool, EditorOutcome) {
        let nothing = EditorOutcome::Nothing;
        let band_at = |editor: &EditorInstance, position| editor.view.band_target_at(editor.point_at(position));
        match event {
            MouseEvent::Moved { position } => (self.view.hover(band_at(self, position)), nothing),
            MouseEvent::Exited => (self.view.hover(None), nothing),
            MouseEvent::CaptureLost => (self.view.let_go(), nothing),
            MouseEvent::Pressed { button: MouseButton::Left, position, .. } => (self.view.press(band_at(self, position)), nothing),
            MouseEvent::Released { button: MouseButton::Left, position, .. } => {
                let panned = self.view.end_pan();
                let outcome = self.view.release(band_at(self, position));
                (panned | self.view.act(&mut self.document, measure, outcome), outcome)
            }
            MouseEvent::Released { .. } => (self.view.end_pan(), nothing),
            _ => (false, nothing),
        }
    }
}

/// The zoom a command key stands for, held with Ctrl.
fn zoom_key(key: Key) -> Option<ZoomKey> {
    match key {
        Key::ControlDigit(0) => Some(ZoomKey::Fit),
        Key::ControlDigit(1) => Some(ZoomKey::Actual),
        Key::Plus => Some(ZoomKey::In),
        Key::Minus => Some(ZoomKey::Out),
        _ => None,
    }
}

/// The zoom `event` asks for: a command key held with Ctrl and without Alt.
fn zoom_command(event: &KeyEvent) -> Option<ZoomKey> {
    match *event {
        KeyEvent::Pressed { key, modifiers, .. } if modifiers.control && !modifiers.alt => zoom_key(key),
        _ => None,
    }
}

impl AppState {
    /// A pointer event on the editor `window`.
    pub(in crate::app::state) fn on_snap_editor_mouse(&mut self, window: WindowHandle, event: MouseEvent) {
        let busy = self.snap_editors.holds_output(window);
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        if editor.view.is_exporting() { return self.on_export_mouse(window, event) }
        // An output under way takes no press, and a release drops what the
        // pointer held: no mark lands on a document already flattened.
        if busy && matches!(event, MouseEvent::Pressed { .. } | MouseEvent::Released { .. }) {
            if editor.view.let_go() {
                editor.handle.invalidate_all();
            }
            return;
        }
        if !editor.caption_ready {
            editor.follow_caption();
        }
        // The band asking before a close takes the pointer: nothing under it,
        // nor the chrome round it, is lit or pressed.
        if editor.view.asks_close() {
            let measure = self.render_device.text_core().measure_context();
            let (changed, outcome) = editor.band_mouse(event, &measure);
            if changed {
                window.invalidate_all();
            }
            self.follow_editor_tip(window);
            self.answer_close(window, outcome);
            return self.ask_editor_output(window, outcome);
        }
        let mut outcome = EditorOutcome::Nothing;
        let changed = match event {
            MouseEvent::Moved { position } => {
                let over = editor.target_at(position);
                let (at, shift, measure) = (editor.point_at(position), shift_held(), self.render_device.text_core().measure_context());
                let (panned, drawn) = (editor.view.pan_to(at), editor.view.drag_to(&editor.document, &measure, at, shift));
                let grip = editor.view.hover_grip(&editor.document, at);
                editor.view.hover(over) | panned | drawn | grip | editor.view.drag_track(at) | editor.view.dock_drag(&editor.document, at)
            }
            MouseEvent::Exited => editor.view.hover(None),
            MouseEvent::CaptureLost => editor.view.let_go(),
            MouseEvent::Pressed { button: MouseButton::Left, position, modifiers, .. } => {
                let origin = window.client_origin();
                let at = VirtualPoint { x: origin.x + position.x, y: origin.y + position.y };
                let (rule, now) = (DoubleClick { within: double_click_time(), apart: double_click_rect() }, Instant::now());
                let reaches = editor.arrival.lets_press(at, now, rule);
                let over = editor.target_at(position).filter(|_| reaches);
                let on_canvas = editor.point_at(position);
                // An open text box takes the press first: it places its caret, or closes.
                let measure = self.render_device.text_core().measure_context();
                let typing = reaches && editor.view.is_typing();
                if typing && editor.view.press_while_typing(&mut editor.document, &measure, (over, on_canvas), modifiers.shift) {
                    true
                } else {
                    let panning = reaches && space_held() && editor.view.begin_pan(on_canvas);
                    let on_still = reaches && !panning && over.is_none();
                    let view = &mut editor.view;
                    let opened = on_still && view.reopen_at(&mut editor.document, &measure, (on_canvas, at), (now, rule));
                    let opened = opened || (on_still && view.write_into(&editor.document, &measure, on_canvas));
                    let begun = on_still && (opened || view.begin_mark(on_canvas) || view.begin_text(on_canvas));
                    let drawing = begun || (on_still && view.begin_select(&editor.document, on_canvas, modifiers.shift));
                    let pressed = !panning && (view.press(over) | drawing | view.dock_press(&editor.document, on_canvas, over));
                    // A press on a track of the custom ink's popup takes its value at once.
                    typing | pressed | view.hold_track(on_canvas)
                }
            }
            MouseEvent::Pressed { button: MouseButton::Middle, position, .. } => {
                editor.view.begin_pan(editor.point_at(position));
                false
            }
            MouseEvent::Released { button, position, modifiers } => {
                let panned = editor.view.end_pan();
                if button != MouseButton::Left {
                    return;
                }
                let reaches = editor.arrival.lets_release();
                let over = editor.target_at(position).filter(|_| reaches);
                let held = editor.view.holds_press() | editor.view.holds_mark() | editor.view.holds_drag();
                let (at, measure) = (editor.point_at(position), self.render_device.text_core().measure_context());
                // An edit's drag follows the pointer to where it came up, then ends.
                editor.view.drag_edit(&editor.document, &measure, at, modifiers.shift);
                if let Some(mark) = editor.view.end_mark(at, modifiers.shift) {
                    editor.view.add_mark(&mut editor.document, mark);
                }
                if let Some(edit) = editor.view.end_select(&editor.document, at, modifiers.shift) {
                    editor.view.make_edit(&mut editor.document, &edit);
                }
                let docked = editor.view.dock_release(&mut editor.document, at);
                outcome = editor.view.release(over);
                held | panned | docked | editor.view.act(&mut editor.document, &measure, outcome)
            }
            MouseEvent::Wheel { delta, position, modifiers } => {
                let notches = delta as f32 / WHEEL_NOTCH;
                editor.view.wheel(notches, (modifiers.control, modifiers.shift), editor.point_at(position))
            }
            _ => false,
        };
        if changed {
            window.invalidate_all();
        }
        self.follow_text_caret(window, false);
        self.follow_editor_tip(window);
        self.carry_video_asks(window);
        if let EditorOutcome::Caption(part) = outcome {
            window.post_system_command(command_of(part, window.is_maximized()));
        }
        if outcome == EditorOutcome::PickInk {
            self.pick_for_ink(window);
        }
        self.answer_close(window, outcome);
        self.answer_video_outcome(window, outcome);
        self.ask_editor_output(window, outcome);
    }

    /// A key on the editor `window`: the band's own while it asks; Esc
    /// closes a menu that is open, drops a mark or a drag in the making,
    /// clears the selection, else closes the window, as Ctrl+W does; Ctrl
    /// with 0, 1, plus or minus sets the zoom; the rest are the editor's own
    /// keys (`keys`).
    pub(in crate::app::state) fn on_snap_editor_key(&mut self, window: WindowHandle, event: KeyEvent) {
        // An output under way takes no key, and an export only its question's.
        if !matches!(event, KeyEvent::Released { .. }) && self.snap_editors.holds_output(window) {
            return;
        }
        if self.snap_editors.find(window).is_some_and(|editor| editor.view.is_exporting()) { return self.on_export_key(window, event) }
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        // Shift alone moves the mark in the making, with the pointer still.
        if let KeyEvent::Pressed { key: Key::Shift, .. } | KeyEvent::Released { key: Key::Shift } = event {
            let shift = matches!(event, KeyEvent::Pressed { .. });
            if editor.view.hold_shift(shift) {
                window.invalidate_all();
            }
            return;
        }
        // Any key coming up ends a held arrow's single step.
        if matches!(event, KeyEvent::Released { .. }) {
            editor.view.end_nudge();
        }
        if !editor.arrival.lets_key(&event) {
            return;
        }
        // The band asking before a close takes its own keys and no other.
        if editor.view.asks_close() {
            if let Some(key) = band_key(&event) {
                let measure = self.render_device.text_core().measure_context();
                let outcome = editor.view.band_key_on(key, &mut editor.document, &measure);
                window.invalidate_all();
                self.answer_close(window, outcome);
                self.ask_editor_output(window, outcome);
            }
            return;
        }
        if closes_window(&event) {
            window.post_system_command(SystemCommand::Close);
            return;
        }
        if editor.view.holds_ink_popup() && zoom_command(&event).is_none() {
            self.key_in_ink_popup(window, event);
            return;
        }
        if editor.view.is_typing() && zoom_command(&event).is_none() {
            self.type_in_snap_editor(window, &event);
            return;
        }
        let measure = self.render_device.text_core().measure_context();
        let mut outcome = EditorOutcome::Nothing;
        let changed = match event {
            // A held Esc is one Esc.
            KeyEvent::Pressed { key: Key::Escape, repeat: true, .. } => false,
            KeyEvent::Pressed { key: Key::Escape, .. } if editor.view.escape() => true,
            KeyEvent::Pressed { key: Key::Escape, .. } => {
                window.post_system_command(SystemCommand::Close);
                false
            }
            _ => match zoom_command(&event) {
                Some(zoom) => editor.view.zoom_key(zoom),
                // The view's own key handling, its outcome kept for an output.
                None => editor_key(&event).is_some_and(|key| {
                    let effect = editor.view.key(key, &editor.document);
                    if effect.amend {
                        editor.document.undo();
                    }
                    let edited = effect.edit.inspect(|edit| editor.view.make_edit(&mut editor.document, edit)).is_some();
                    outcome = effect.outcome;
                    effect.redraw | edited | editor.view.act(&mut editor.document, &measure, outcome)
                }),
            },
        };
        if changed {
            window.invalidate_all();
        }
        // Enter on a selected text mark opened it.
        self.follow_text_caret(window, false);
        self.carry_video_asks(window);
        self.ask_editor_output(window, outcome);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::zoom_key;
    use crate::platform::Key;
    use crate::ui::ZoomKey;

    #[test]
    fn ctrl_0_and_1_plus_and_minus_set_the_zoom_and_no_other_key_does() {
        assert_eq!(zoom_key(Key::ControlDigit(0)), Some(ZoomKey::Fit));
        assert_eq!(zoom_key(Key::ControlDigit(1)), Some(ZoomKey::Actual));
        assert_eq!(zoom_key(Key::Plus), Some(ZoomKey::In));
        assert_eq!(zoom_key(Key::Minus), Some(ZoomKey::Out));
        assert_eq!(zoom_key(Key::ControlDigit(2)), None);
        assert_eq!(zoom_key(Key::Letter('Z')), None);
    }
}
