//! Where a lifted tile is aimed inside the open folder's panel: the slot under
//! the lifted tile's centre, among the tiles there without it, as the page
//! grid snaps a tile to the cell under it. The slot aimed at keeps the aim
//! until the centre goes 12 DIP past its cell, so a tile held on the border
//! between two slots never flickers between them. The folder's own tile is
//! not counted when the tile came from it.

// -- Crate Imports --
use super::{DragFrame, DragSession, DragSource, DragTarget};
use crate::render::LogicalPoint;
use crate::ui::start::tiles::box_size;

/// A folder's tiles sit on a pitch of 96 DIP, four across, each 88 wide.
const FOLDER_PITCH: f32 = 96.0;
const FOLDER_TILE: f32 = 88.0;
const FOLDER_COLUMNS: usize = 4;
/// A folder's first column, from the panel's left.
const FOLDER_LEFT: f32 = 16.0;
/// How far past its slot's cell the lifted tile's centre goes before another
/// slot takes the aim.
const SLOT_HOLD: f32 = 12.0;

impl DragSession {
    /// Aim inside the open folder, or report that the pointer left its panel.
    pub(super) fn aim_folder(&mut self, frame: &DragFrame<'_>, point: LogicalPoint) -> Option<()> {
        let folder = frame.folder?;
        if !folder.panel.contains(point) {
            return None;
        }
        let aimed = self.target == DragTarget::Folder;
        self.clear_dwell(false);
        self.plan = None;
        self.target = DragTarget::Folder;
        let own = self.source == DragSource::Folder && self.from(frame, folder.spot);
        let rest = folder.count - usize::from(own);
        // The lifted tile's centre, from the first slot's cell: a slot's cell
        // is its tile with half the gap between tiles around it.
        let lifted = self.lifted_rect(box_size(self.footprint));
        let half_gap = (FOLDER_PITCH - FOLDER_TILE) / 2.0;
        let x = (lifted.left + lifted.right) / 2.0 - folder.panel.left - FOLDER_LEFT + half_gap;
        let y = (lifted.top + lifted.bottom) / 2.0 - folder.panel.top - folder.body_top + folder.scroll + half_gap;
        if aimed && slot_holds(self.folder_insert, x, y) {
            return Some(());
        }
        let column = (x / FOLDER_PITCH).floor().clamp(0.0, (FOLDER_COLUMNS - 1) as f32) as usize;
        let row = (y / FOLDER_PITCH).floor().max(0.0) as usize;
        self.folder_insert = (row * FOLDER_COLUMNS + column).min(rest);
        Some(())
    }
}

/// Whether the cell of slot `slot`, grown by the hold, reaches `(x, y)`,
/// measured from the first slot's cell.
fn slot_holds(slot: usize, x: f32, y: f32) -> bool {
    let reaches = |offset: f32, start: f32| offset >= start - SLOT_HOLD && offset < start + FOLDER_PITCH + SLOT_HOLD;
    let left = (slot % FOLDER_COLUMNS) as f32 * FOLDER_PITCH;
    let top = (slot / FOLDER_COLUMNS) as f32 * FOLDER_PITCH;
    reaches(x, left) && reaches(y, top)
}
