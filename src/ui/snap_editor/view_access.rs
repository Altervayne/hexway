//! What the window and the pointer ask of the editor's view: the window's
//! state, the device's change, where the last frame drew each target and what
//! the pointer is over.

// -- Crate Imports --
use super::EditorView;
use super::target::EditorTarget;
use crate::render::{LogicalPoint, LogicalRect};

impl EditorView {
    /// Whether `target` is under the pointer, and whether it is held down.
    pub(super) fn is_hot(&self, target: EditorTarget) -> (bool, bool) {
        (self.hover == Some(target), self.pressed == Some(target))
    }

    /// The window is in front, and whether it is maximized.
    pub fn set_window(&mut self, active: bool, maximized: bool) {
        (self.active, self.maximized) = (active, maximized);
    }

    /// The device is new: the paths and layouts built for the old one go.
    pub fn forget_paths(&mut self) {
        self.paths.clear();
    }

    /// Still pixels to a DIP of the screen the capture was taken on.
    pub fn capture_scale(&self) -> f32 {
        self.capture_scale
    }

    /// The target the last frame drew at `point`, the one drawn last when
    /// they overlap.
    pub fn target_at(&self, point: LogicalPoint) -> Option<EditorTarget> {
        self.hits.iter().rev().find(|(bounds, _)| bounds.contains(point)).map(|(_, target)| *target)
    }

    /// The pointer moved over `target`; whether the view changed.
    pub fn hover(&mut self, target: Option<EditorTarget>) -> bool {
        std::mem::replace(&mut self.hover, target) != target
    }

    /// The controls drawn in the title bar as the last frame placed them,
    /// which take clicks rather than drag the window.
    pub fn caption_controls(&self) -> Vec<LogicalRect> {
        let in_caption = |target: &EditorTarget| matches!(target, EditorTarget::Undo | EditorTarget::Redo);
        self.hits.iter().filter(|(_, target)| in_caption(target)).map(|(bounds, _)| *bounds).collect()
    }
}
