//! What reaches a Hexsnap editor from the pointer and the keys. The pointer
//! lights what it is over (the caption buttons, Undo and Redo, the rail's
//! cells, the strip's parts, Done and its menu, the zoom's cells and menu),
//! and a press and its release on the same place act: the chrome changes
//! itself, and a caption button asks the window for its command. Over the
//! canvas the wheel zooms with Ctrl and scrolls without, and a drag with the
//! middle button or with Space held pans; Ctrl with 0, 1, plus or minus sets
//! the zoom. A drag of a drawing tool makes a mark, added to the document
//! when the button comes up. Esc closes a menu that is open, or drops a mark
//! in the making, else closes the window, each through the one close
//! request. The tail of the input that confirmed the capture is held back
//! first (`arrival`).

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::EditorInstance;
use super::caption::command_of;
use crate::platform::{
    Key, KeyEvent, MouseButton, MouseEvent, PhysicalPoint, SystemCommand, WindowHandle, double_click_rect, double_click_time,
    shift_held, space_held,
};
use crate::render::{DpiScale, LogicalPoint};
use crate::screen_tools::{DoubleClick, VirtualPoint};
use crate::ui::{EditorOutcome, EditorTarget, NewMark, ZoomKey};

/// One wheel notch, in the wheel's own units.
const WHEEL_NOTCH: f32 = 120.0;

impl EditorInstance {
    /// `position`, a client pixel, in the window's DIPs.
    fn point_at(&self, position: PhysicalPoint) -> LogicalPoint {
        let (dpi, _) = self.surface.scale_and_size();
        let scale = DpiScale::from_dots_per_inch(dpi);
        LogicalPoint { x: scale.physical_to_logical(position.x), y: scale.physical_to_logical(position.y) }
    }

    /// The place the pointer is over, from the last frame.
    fn target_at(&self, position: PhysicalPoint) -> Option<EditorTarget> {
        self.view.target_at(self.point_at(position))
    }

    /// Add the mark a drag made, over the others. One the document refuses
    /// (a cap) leaves it as it was, and the status bar says why.
    fn add_mark(&mut self, mark: NewMark) {
        if let Err(refusal) = self.document.add(mark.kind, mark.ink, mark.width) {
            self.view.refused(refusal);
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

impl AppState {
    /// A pointer event on the editor `window`.
    pub(in crate::app::state) fn on_snap_editor_mouse(&mut self, window: WindowHandle, event: MouseEvent) {
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        if !editor.caption_ready {
            editor.follow_caption();
        }
        let mut outcome = EditorOutcome::Nothing;
        let changed = match event {
            MouseEvent::Moved { position } => {
                let over = editor.target_at(position);
                let at = editor.point_at(position);
                let (panned, drawn) = (editor.view.pan_to(at), editor.view.drag_mark(at, shift_held()));
                editor.view.hover(over) | panned | drawn
            }
            MouseEvent::Exited => editor.view.hover(None),
            MouseEvent::CaptureLost => editor.view.let_go(),
            MouseEvent::Pressed { button: MouseButton::Left, position, .. } => {
                let origin = window.client_origin();
                let at = VirtualPoint { x: origin.x + position.x, y: origin.y + position.y };
                let rule = DoubleClick { within: double_click_time(), apart: double_click_rect() };
                let reaches = editor.arrival.lets_press(at, Instant::now(), rule);
                let over = editor.target_at(position).filter(|_| reaches);
                let on_canvas = editor.point_at(position);
                let panning = reaches && space_held() && editor.view.begin_pan(on_canvas);
                let drawing = reaches && !panning && over.is_none() && editor.view.begin_mark(on_canvas);
                !panning && (editor.view.press(over) | drawing)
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
                let held = editor.view.holds_press() | editor.view.holds_mark();
                if let Some(mark) = editor.view.end_mark(editor.point_at(position), modifiers.shift) {
                    editor.add_mark(mark);
                }
                outcome = editor.view.release(over);
                held | panned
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
        self.follow_editor_tip(window);
        if let EditorOutcome::Caption(part) = outcome {
            window.post_system_command(command_of(part, window.is_maximized()));
        }
    }

    /// A key on the editor `window`: Esc closes a menu that is open, else the
    /// window; Ctrl with 0, 1, plus or minus sets the zoom.
    pub(in crate::app::state) fn on_snap_editor_key(&mut self, window: WindowHandle, event: KeyEvent) {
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
        if !editor.arrival.lets_key(&event) {
            return;
        }
        let KeyEvent::Pressed { key, modifiers, .. } = event else {
            return;
        };
        let changed = match key {
            Key::Escape if editor.view.escape() => true,
            Key::Escape => {
                window.post_system_command(SystemCommand::Close);
                false
            }
            _ if modifiers.control && !modifiers.alt => zoom_key(key).is_some_and(|zoom| editor.view.zoom_key(zoom)),
            _ => false,
        };
        if changed {
            window.invalidate_all();
        }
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
