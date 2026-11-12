//! What Hexspan's overlay does with a held measurement and the arrow keys:
//! Enter or Ctrl+C copies the measurement and closes the session, and an
//! arrow moves the pointer by pixels.

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::ActiveTool;
use crate::platform::{Key, KeyModifiers, PhysicalPoint, cursor_position, set_cursor_position};
use crate::screen_tools::{SessionInput, VirtualPoint};

impl AppState {
    /// Enter or Ctrl+C: copy what is held, and close.
    pub(super) fn copy_held_measurement(&mut self) {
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
    pub(super) fn copy_measurement(&mut self, text: String, close: bool) {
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
