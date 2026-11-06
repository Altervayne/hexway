//! Which of the screen tools' windows a draw or a pointer event is for: an
//! overlay, Hexsnap's chip, or a recording's chrome, whose control bar is
//! the only part that hears the pointer.

// -- Crate Imports --
use super::super::AppState;
use crate::platform::{MouseEvent, WindowHandle};

impl AppState {
    /// The system asked `window` to draw: whether it is a screen tool's, an
    /// overlay, the chip or a recording's.
    pub(in crate::app::state) fn redraw_screen_tool(&mut self, window: WindowHandle) -> bool {
        if self.redraw_recording(window) {
            return true;
        }
        if !self.screen_tool.snap_chip.owns(window) {
            return self.redraw_overlay(window);
        }
        self.redraw_snap_chip();
        true
    }

    /// A pointer event on a screen tool's window: an overlay, the chip, or a
    /// recording's bar.
    pub(in crate::app::state) fn on_screen_tool_mouse(&mut self, window: WindowHandle, event: MouseEvent) {
        if self.screen_tool.recording.as_ref().is_some_and(|recording| recording.owns(window)) {
            return self.on_record_bar_mouse(event);
        }
        match self.screen_tool.snap_chip.owns(window) {
            true => self.on_snap_chip_mouse(event),
            false => self.on_overlay_mouse(window, event),
        }
    }
}
