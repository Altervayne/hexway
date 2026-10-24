//! Where a lifted tile is aimed inside the open folder's panel: between the
//! tiles there, by the half of a tile the pointer is over, the folder's own
//! tile not counted when the tile came from it.

// -- Crate Imports --
use super::{DragFrame, DragSession, DragSource, DragTarget};
use crate::render::LogicalPoint;

/// A folder's tiles sit on a pitch of 96 DIP, four across, each 88 wide.
const FOLDER_PITCH: f32 = 96.0;
const FOLDER_TILE: f32 = 88.0;
const FOLDER_COLUMNS: f32 = 4.0;
/// A folder's first column, from the panel's left.
const FOLDER_LEFT: f32 = 16.0;

impl DragSession {
    /// Aim inside the open folder, or report that the pointer left its panel.
    pub(super) fn aim_folder(&mut self, frame: &DragFrame<'_>, point: LogicalPoint) -> Option<()> {
        let folder = frame.folder?;
        if !folder.panel.contains(point) {
            return None;
        }
        self.clear_dwell(false);
        self.plan = None;
        self.target = DragTarget::Folder;
        let own = self.source == DragSource::Folder && self.from(frame, folder.spot);
        let rest = folder.count - usize::from(own);
        let x = point.x - folder.panel.left - FOLDER_LEFT;
        let y = point.y - folder.panel.top - folder.body_top + folder.scroll;
        let column = (x / FOLDER_PITCH).floor().clamp(0.0, FOLDER_COLUMNS - 1.0);
        let row = (y / FOLDER_PITCH).floor().max(0.0);
        let half = ((x - column * FOLDER_PITCH) / FOLDER_TILE >= 0.5) as usize;
        let insert = (row * FOLDER_COLUMNS + column) as usize + half;
        self.folder_insert = insert.min(rest);
        Some(())
    }
}
