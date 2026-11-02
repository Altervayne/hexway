//! A lifted tile's release: what dropping it at a point does. On another
//! page's dot it goes there; outside Start or off the grid it cancels; back on
//! its own folder or its own cell it changes nothing; a drop the page has no
//! room for is refused.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{DragDrop, DragFrame, DragSession, DragSource, DragTarget, Spot};
use crate::config::Footprint;
use crate::render::LogicalPoint;

impl DragSession {
    /// The release at `point`: what it does.
    pub(in crate::ui::start) fn release(
        &mut self,
        frame: &DragFrame<'_>,
        point: LogicalPoint,
        now: Instant,
    ) -> DragDrop {
        self.update(frame, point, now);
        self.merge_due_by(now);
        if self.source == DragSource::Resize {
            let (columns, rows) = self.footprint;
            return match &self.plan {
                Some(plan) if !plan.fits() => DragDrop::Refused,
                _ => DragDrop::Resize(Footprint::new(columns, rows)),
            };
        }
        if let Some((_, page)) = frame.dots.iter().find(|(dot, page)| dot.contains(point) && *page != self.item.page) {
            return DragDrop::ToPage(*page);
        }
        if matches!(self.target, DragTarget::Outside | DragTarget::OffGrid) {
            return DragDrop::Cancel;
        }
        let own_folder = self.source == DragSource::Folder && self.item.page == frame.page;
        let own = Spot {
            index: self.item.index,
            inner: self.item.tab.map(|spot| spot.index),
        };
        if own_folder && self.target == DragTarget::Page && (self.merge == Some(own) || self.over_tile == Some(own)) {
            return DragDrop::Cancel;
        }
        if self.target == DragTarget::Folder {
            let Some(folder) = frame.folder else {
                return DragDrop::Cancel;
            };
            return DragDrop::IntoFolder {
                folder: folder.spot,
                index: Some(self.folder_insert),
            };
        }
        if let DragTarget::Pill { panel, tab } = self.target {
            return DragDrop::IntoTab { panel, tab, cell: None };
        }
        if let Some(tile) = self.merge {
            return DragDrop::Merge(tile);
        }
        let Some(plan) = &self.plan else {
            return DragDrop::Cancel;
        };
        if !plan.fits() {
            return DragDrop::Refused;
        }
        if let Some((panel, tab)) = plan.tab {
            let at = |inner: usize| frame.panel(panel)?.cells.get(inner).map(|cell| (cell.column, cell.row));
            let lifted = self.lifted_inner(frame.page, panel, tab);
            if lifted.and_then(at) == Some(plan.anchor) {
                return DragDrop::Nothing;
            }
            return DragDrop::IntoTab {
                panel,
                tab,
                cell: Some(plan.anchor),
            };
        }
        let own_cell = frame
            .cells
            .get(self.item.index)
            .map(|cell| (cell.column, cell.row));
        if self.lifted_on_page(frame) && own_cell == Some(plan.anchor) {
            return DragDrop::Nothing;
        }
        DragDrop::Place {
            page: frame.page,
            cell: plan.anchor,
        }
    }
}
