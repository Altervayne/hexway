//! What reaches a Hexsnap editor from the pointer and the keys. The pointer
//! lights what it is over (the caption buttons, Undo and Redo, the rail's
//! cells, the strip's parts, Done and its menu), and a press and its release
//! on the same place act: the chrome changes itself, and a caption button
//! asks the window for its command. Esc closes Done's menu, else the window,
//! each through the one close request. The tail of the input that confirmed
//! the capture is held back first (`arrival`).

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::EditorInstance;
use super::caption::command_of;
use crate::platform::{
    Key, KeyEvent, MouseButton, MouseEvent, PhysicalPoint, SystemCommand, WindowHandle, double_click_rect, double_click_time,
};
use crate::render::{DpiScale, LogicalPoint};
use crate::screen_tools::{DoubleClick, VirtualPoint};
use crate::ui::{EditorOutcome, EditorTarget};

impl EditorInstance {
    /// The place the pointer is over, from the last frame.
    fn target_at(&self, position: PhysicalPoint) -> Option<EditorTarget> {
        let (dpi, _) = self.surface.scale_and_size();
        let scale = DpiScale::from_dots_per_inch(dpi);
        let point = LogicalPoint { x: scale.physical_to_logical(position.x), y: scale.physical_to_logical(position.y) };
        self.view.target_at(point)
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
                editor.view.hover(over)
            }
            MouseEvent::Exited => editor.view.hover(None),
            MouseEvent::CaptureLost => editor.view.let_go(),
            MouseEvent::Pressed { button: MouseButton::Left, position, .. } => {
                let origin = window.client_origin();
                let at = VirtualPoint { x: origin.x + position.x, y: origin.y + position.y };
                let rule = DoubleClick { within: double_click_time(), apart: double_click_rect() };
                let reaches = editor.arrival.lets_press(at, Instant::now(), rule);
                let over = editor.target_at(position).filter(|_| reaches);
                editor.view.press(over)
            }
            MouseEvent::Released { button: MouseButton::Left, position, .. } => {
                let reaches = editor.arrival.lets_release();
                let over = editor.target_at(position).filter(|_| reaches);
                let held = editor.view.holds_press();
                outcome = editor.view.release(over);
                held
            }
            _ => false,
        };
        if changed {
            window.invalidate_all();
        }
        if let EditorOutcome::Caption(part) = outcome {
            window.post_system_command(command_of(part, window.is_maximized()));
        }
    }

    /// A key on the editor `window`: Esc closes Done's menu when it is open,
    /// else the window.
    pub(in crate::app::state) fn on_snap_editor_key(&mut self, window: WindowHandle, event: KeyEvent) {
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        if !editor.arrival.lets_key(&event) || !matches!(event, KeyEvent::Pressed { key: Key::Escape, .. }) {
            return;
        }
        if editor.view.escape() {
            window.invalidate_all();
        } else {
            window.post_system_command(SystemCommand::Close);
        }
    }
}
