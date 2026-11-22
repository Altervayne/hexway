//! The pointer's shape over a Hexsnap editor, as its view decides it: the
//! text cursor in an open text box and over a text mark while Text is armed
//! or a box is open, the grip's own resize cursor over a lone selected mark's
//! grips and while one is pulled, the move cursor over a selected mark and
//! while the selection moves, else the arrow. A grip's cursor is the one an
//! overlay's grips show too.

// -- Crate Imports --
use super::super::AppState;
use crate::platform::{PhysicalPoint, PointerShape, WindowHandle};
use crate::screen_tools::GripShape;
use crate::ui::EditorPointer;

/// The cursor a grip of `shape` shows, over an overlay or an editor.
pub(in crate::app::state) fn grip_pointer(shape: GripShape) -> PointerShape {
    match shape {
        GripShape::Move => PointerShape::Move,
        GripShape::Horizontal => PointerShape::ResizeHorizontal,
        GripShape::Vertical => PointerShape::ResizeVertical,
        GripShape::NwSe => PointerShape::ResizeNwSe,
        GripShape::NeSw => PointerShape::ResizeNeSw,
    }
}

impl AppState {
    /// The pointer's shape at `position` over `window`, when it is an editor.
    pub(in crate::app::state) fn snap_editor_shape_at(&self, window: WindowHandle, position: PhysicalPoint) -> Option<PointerShape> {
        let editor = self.snap_editors.find(window)?;
        Some(match editor.view.pointer_at(&editor.document, editor.point_at(position)) {
            EditorPointer::Arrow => PointerShape::Arrow,
            EditorPointer::Text => PointerShape::Text,
            EditorPointer::Grip(shape) => grip_pointer(shape),
        })
    }
}
