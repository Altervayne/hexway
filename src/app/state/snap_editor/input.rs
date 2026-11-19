//! What reaches a Hexsnap editor from the pointer and the keys: the Close
//! cell lights under the pointer, a press and its release on it close the
//! window, and Esc closes it, each through the one close request. The tail
//! of the input that confirmed the capture is held back first (`arrival`).

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::{caption_map, on_close};
use crate::platform::{
    Key, KeyEvent, MouseButton, MouseEvent, SystemCommand, WindowHandle, double_click_rect, double_click_time,
};
use crate::screen_tools::{DoubleClick, VirtualPoint};

impl AppState {
    /// A pointer event on the editor `window`.
    pub(in crate::app::state) fn on_snap_editor_mouse(&mut self, window: WindowHandle, event: MouseEvent) {
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        if !editor.caption_ready {
            editor.follow_caption();
        }
        let (dpi, size) = editor.surface.scale_and_size();
        let map = caption_map(size.width, dpi);
        let before = editor.close;
        match event {
            MouseEvent::Moved { position } => editor.close.hovered = on_close(&map, position),
            MouseEvent::Exited => editor.close.hovered = false,
            MouseEvent::Pressed { button: MouseButton::Left, position, .. } => {
                let origin = window.client_origin();
                let at = VirtualPoint { x: origin.x + position.x, y: origin.y + position.y };
                let rule = DoubleClick { within: double_click_time(), apart: double_click_rect() };
                let reaches = editor.arrival.lets_press(at, Instant::now(), rule);
                editor.close.pressed = reaches && on_close(&map, position);
            }
            MouseEvent::Released { button: MouseButton::Left, position, .. } => {
                let reaches = editor.arrival.lets_release();
                let pressed = std::mem::take(&mut editor.close.pressed);
                if reaches && pressed && on_close(&map, position) {
                    window.post_system_command(SystemCommand::Close);
                }
            }
            _ => {}
        }
        if editor.close != before {
            window.invalidate_all();
        }
    }

    /// A key on the editor `window`: Esc closes it.
    pub(in crate::app::state) fn on_snap_editor_key(&mut self, window: WindowHandle, event: KeyEvent) {
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        if editor.arrival.lets_key(&event) && matches!(event, KeyEvent::Pressed { key: Key::Escape, .. }) {
            window.post_system_command(SystemCommand::Close);
        }
    }
}
