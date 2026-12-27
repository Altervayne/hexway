//! What a restart would lose of the open editors, for the update that waits
//! for it.

// -- Crate Imports --
use super::super::SnapEditors;
use crate::platform::WindowHandle;

impl SnapEditors {
    /// The window of the first editor `holds_unsaved` speaks of.
    pub(in crate::app::state) fn unsaved_window(&self) -> Option<WindowHandle> {
        self.open.iter().find(|editor| editor.asks_before_closing()).map(|editor| editor.handle)
    }
}
