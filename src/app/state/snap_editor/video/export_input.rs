//! What a window answers while it exports a recording: it sits under the
//! scrim, so the pointer lights and presses only Close, Cancel and the
//! question a close asked, and the keys are the question's own; Esc and
//! Ctrl+W ask to close, which asks whether to stop the export.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::super::AppState;
use super::super::EditorInstance;
use super::super::caption::command_of;
use super::super::keys::{band_key, closes_window};
use crate::platform::{Key, KeyEvent, MouseButton, MouseEvent, SystemCommand, WindowHandle};
use crate::ui::EditorOutcome;

impl AppState {
    /// A pointer event on the editor `window` while it exports: only the
    /// lit parts light and answer.
    pub(in crate::app::state::snap_editor) fn on_export_mouse(&mut self, window: WindowHandle, event: MouseEvent) {
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        let over = |editor: &EditorInstance, position| editor.view.target_at(editor.point_at(position));
        let (changed, outcome) = match event {
            MouseEvent::Moved { position } => (editor.view.hover(over(editor, position)), EditorOutcome::Nothing),
            MouseEvent::Exited | MouseEvent::CaptureLost => (editor.view.let_go(), EditorOutcome::Nothing),
            MouseEvent::Pressed { button: MouseButton::Left, position, .. } => (editor.view.press(over(editor, position)), EditorOutcome::Nothing),
            MouseEvent::Released { button: MouseButton::Left, position, .. } => (true, editor.view.release(over(editor, position))),
            _ => (false, EditorOutcome::Nothing),
        };
        if changed {
            window.invalidate_all();
        }
        if let EditorOutcome::Caption(part) = outcome {
            window.post_system_command(command_of(part, window.is_maximized()));
        }
        self.answer_close(window, outcome);
        self.ask_video_output(window, outcome);
    }

    /// A key on the editor `window` while it exports: the question a close
    /// asked takes its own keys, none of them on a repeat; Esc and Ctrl+W
    /// ask to close.
    pub(in crate::app::state::snap_editor) fn on_export_key(&mut self, window: WindowHandle, event: KeyEvent) {
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        if editor.view.asks_stop() {
            if let Some(key) = band_key(&event) {
                let outcome = editor.view.stop_key(key, Instant::now());
                window.invalidate_all();
                self.answer_close(window, outcome);
            }
            return;
        }
        let escape = matches!(event, KeyEvent::Pressed { key: Key::Escape, repeat: false, .. });
        if escape || closes_window(&event) {
            window.post_system_command(SystemCommand::Close);
        }
    }
}
