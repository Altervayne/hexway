//! What Hexspan's overlay does with a held measurement and the arrow keys:
//! Enter or Ctrl+C copies the measurement, noting it in the history, and
//! closes the session, and an arrow moves the pointer by pixels.

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::ActiveTool;
use crate::config::RulerMode;
use crate::platform::{Key, KeyModifiers, PhysicalPoint, cursor_position, set_cursor_position};
use crate::screen_tools::{Mode, SessionInput, VirtualPoint};
use crate::ui::LineOffer;
use crate::ui::copy::{Phrase, SPAN_COPIED};
use super::super::module_history::history_link_drawn;
use super::super::run_chip::LINE_SHOWN_FOR;
use std::time::Instant;

/// The mode Hexspan's file names for `mode`.
fn ruler_mode(mode: Mode) -> RulerMode {
    match mode {
        Mode::Spacing => RulerMode::Spacing,
        Mode::Line => RulerMode::Line,
        Mode::Box => RulerMode::Box,
    }
}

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

    /// Note the measurement in the history and put `text` on the
    /// clipboard; when `close`, the session ends and the run chip then says
    /// what was copied.
    pub(super) fn copy_measurement(&mut self, text: String, close: bool) {
        let measured = match self.screen_tool.session.as_ref().map(|session| &session.tool) {
            Some(ActiveTool::Span(tool)) => tool.measured_size().map(|size| (ruler_mode(tool.mode()), size)),
            _ => None,
        };
        if let Some((mode, size)) = measured {
            self.note_measure(mode, size, &text);
        }
        self.copy_to_clipboard(self.host.handle(), text.clone());
        if !close {
            return self.invalidate_overlays();
        }
        if let Some(session) = self.screen_tool.session.as_mut() {
            session.copied = Some(text);
        }
        self.feed_session(SessionInput::Finished);
    }

    /// Say on the run chip that the measurement `text` was copied, with the
    /// link to the history it was noted in.
    pub(super) fn say_measure_copied(&mut self, text: String) {
        let line = Phrase::new(SPAN_COPIED).with("value", text);
        let offer = history_link_drawn(self.role.is_module()).then_some(LineOffer::History);
        self.runs.runner.note_line(line, offer, LINE_SHOWN_FOR, Instant::now());
        self.after_runner_input(Vec::new());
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::ruler_mode;
    use crate::config::RulerMode;
    use crate::screen_tools::Mode;

    #[test]
    fn each_tool_mode_is_noted_as_the_mode_hexspan_s_file_names() {
        let noted: Vec<RulerMode> = Mode::ALL.into_iter().map(ruler_mode).collect();
        assert_eq!(noted, [RulerMode::Spacing, RulerMode::Line, RulerMode::Box]);
    }
}
