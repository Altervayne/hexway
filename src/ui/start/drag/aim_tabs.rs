//! A drag over a tab panel. On a tab's pill a hold of 400 ms shows that tab,
//! and a release there puts the item in the tab's first free cell. Over the
//! well the item snaps to the shown tab's own cells and the drop is planned
//! there, pushing only inside that tab, refused when the tab has no room; a
//! tile's middle half merges there as on the page. A panel never aims into a
//! tab, its own or another's.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{DOT_DWELL, DragFrame, DragSession, DragTarget, DropPlan, DwellZone, PanelFrame, Spot};
use crate::config::{Anchor, CellPlacement, GridBounds, StartItem, cell_at, make_room};
use crate::render::LogicalPoint;
use crate::ui::start::flow::{PITCH, Placed};

impl DragSession {
    /// Aim over a tab panel's strip or well, if the pointer is over one;
    /// whether the drop's plan changed.
    pub(super) fn aim_panels(&mut self, frame: &DragFrame<'_>, point: LogicalPoint, now: Instant) -> Option<bool> {
        if self.panel {
            return None;
        }
        let panel = frame
            .panels
            .iter()
            .find(|panel| panel.band.contains(point) || panel.well.contains(point))?;
        if panel.band.contains(point) {
            let pill = panel
                .pills
                .iter()
                .find(|(_, rect)| rect.left <= point.x && point.x < rect.right)
                .map(|(tab, _)| *tab);
            match pill {
                Some(tab) => {
                    self.target = DragTarget::Pill { panel: panel.index, tab };
                    // Every pill traces its hold, the shown one's too; once done
                    // it stays closed while the pointer stays.
                    if self.held_pill == Some((panel.index, tab)) {
                        self.clear_dwell(false);
                    } else {
                        self.set_dwell(DwellZone::Pill { panel: panel.index, tab }, DOT_DWELL, None, now);
                    }
                }
                None => {
                    self.target = DragTarget::OffGrid;
                    self.clear_dwell(false);
                }
            }
            return Some(self.set_plan(None));
        }
        Some(self.aim_well(frame, panel, point, now))
    }

    /// The place in the tab `panel` shows of the lifted item, when it comes
    /// from there itself, not from a group in it.
    pub(in crate::ui::start) fn lifted_inner(&self, frame_page: usize, panel: usize, shown: usize) -> Option<usize> {
        let spot = self.item.tab?;
        let here = self.item.page == frame_page && self.item.index == panel && spot.tab == shown;
        (here && self.item.folder_index.is_none() && self.source != super::DragSource::Folder).then_some(spot.index)
    }

    /// Where the item a size handle resizes sits, and the grid it sits on:
    /// the page's, or its tab's.
    pub(super) fn resized_place(&self, frame: &DragFrame<'_>) -> (Option<Anchor>, GridBounds) {
        let at = |cell: &CellPlacement| (cell.column, cell.row);
        match self.item.tab {
            None => (frame.cells.get(self.item.index).map(at), frame.grid),
            Some(spot) => match frame.panel(self.item.index) {
                Some(panel) => (panel.cells.get(spot.index).map(at), panel.grid),
                None => (None, frame.grid),
            },
        }
    }

    /// Plan, on the grid of its tab, the place of the item whose size handle
    /// is dragged, from `anchor`; whether the plan changed.
    pub(super) fn replan_in_tab(&mut self, frame: &DragFrame<'_>, anchor: Option<Anchor>) -> bool {
        let plan = anchor.and_then(|anchor| {
            let panel = frame.panel(self.item.index)?;
            let others = self.tab_cells(frame, panel);
            Some(self.plan_in_tab(frame, panel, anchor, &others))
        });
        self.set_plan(plan)
    }

    /// The cells of the shown tab's items but the lifted one, by their place.
    fn tab_cells(&self, frame: &DragFrame<'_>, panel: &PanelFrame<'_>) -> Vec<(usize, CellPlacement)> {
        let lifted = self.lifted_inner(frame.page, panel.index, panel.shown);
        (0..panel.items.len())
            .filter(|inner| Some(*inner) != lifted)
            .filter_map(|inner| Some((inner, *panel.cells.get(inner)?)))
            .collect()
    }

    /// Aim over a panel's well: the shown tab's cells, or a merge.
    fn aim_well(&mut self, frame: &DragFrame<'_>, panel: &PanelFrame<'_>, point: LogicalPoint, now: Instant) -> bool {
        self.target = DragTarget::Page;
        let grid = LogicalPoint {
            x: point.x - panel.origin.0,
            y: point.y - panel.origin.1,
        };
        let others = self.tab_cells(frame, panel);
        let over = others
            .iter()
            .find(|(_, cell)| Placed::from(*cell).bounds(0.0, 0.0).contains(grid))
            .copied();
        if let Some((inner, cell)) = over {
            let spot = Spot {
                index: panel.index,
                inner: Some(inner),
            };
            self.over_tile = Some(spot);
            let rect = Placed::from(cell).bounds(0.0, 0.0);
            if self.aims_to_merge(frame, spot, (grid.x - rect.left) / rect.width()) {
                self.merge_dwell(frame.page, spot, point, now);
                return self.set_plan(None);
            }
        }
        self.clear_dwell(false);
        let (columns, rows) = self.footprint;
        let cell = |offset: f32, last: u32| (offset / PITCH).round().clamp(0.0, last as f32) as u32;
        let anchor = (
            cell(self.pointer.x - self.grab.x - panel.origin.0, panel.grid.columns.saturating_sub(columns)),
            cell(self.pointer.y - self.grab.y - panel.origin.1, panel.grid.rows.saturating_sub(rows)),
        );
        let tab = Some((panel.index, panel.shown));
        if self.plan.as_ref().is_some_and(|plan| plan.anchor == anchor && plan.tab == tab) {
            return false;
        }
        let plan = self.plan_in_tab(frame, panel, anchor, &others);
        self.set_plan(Some(plan))
    }

    /// The drop at `anchor` of the shown tab's grid: its other items pushed
    /// aside, or swapped into the place the item left in that same tab.
    fn plan_in_tab(
        &self,
        frame: &DragFrame<'_>,
        panel: &PanelFrame<'_>,
        anchor: Anchor,
        others: &[(usize, CellPlacement)],
    ) -> DropPlan {
        let cells: Vec<CellPlacement> = others.iter().map(|(_, cell)| *cell).collect();
        let dropped = cell_at(anchor, self.footprint);
        let lifted = self
            .lifted_inner(frame.page, panel.index, panel.shown)
            .and_then(|inner| panel.cells.get(inner).copied());
        DropPlan {
            anchor,
            cells: make_room(panel.grid, &cells, dropped, lifted)
                .map(|pushed| others.iter().map(|(inner, _)| *inner).zip(pushed).collect()),
            tab: Some((panel.index, panel.shown)),
        }
    }

    /// `anchor` kept clear of every tab panel on the page while the pointer,
    /// at `grid` from the grid's top-left, is outside it: moved to the side
    /// of the panel the pointer is on, so an item on its way into a panel's
    /// well never pushes the panel away. `None` while the pointer is over a
    /// panel's cells outside its strip and well, or when that side has no
    /// room on the grid. A lifted panel pushes panels as any item does.
    pub(super) fn clear_of_panels(&self, frame: &DragFrame<'_>, anchor: Anchor, grid: LogicalPoint) -> Option<Anchor> {
        if self.panel {
            return Some(anchor);
        }
        let (columns, rows) = self.footprint;
        let (x, y) = (grid.x / PITCH, grid.y / PITCH);
        let panels: Vec<CellPlacement> = self
            .other_cells(frame)
            .into_iter()
            .filter(|(index, _)| matches!(frame.items.get(*index), Some(StartItem::Panel(_))))
            .map(|(_, cell)| cell)
            .collect();
        let mut anchor = anchor;
        for cell in &panels {
            if !overlaps(cell_at(anchor, self.footprint), *cell) {
                continue;
            }
            let (left, top) = (cell.column as f32, cell.row as f32);
            anchor = if y >= top + cell.rows as f32 {
                (anchor.0, cell.row + cell.rows)
            } else if y < top {
                (anchor.0, cell.row.checked_sub(rows)?)
            } else if x < left {
                (cell.column.checked_sub(columns)?, anchor.1)
            } else if x >= left + cell.columns as f32 {
                (cell.column + cell.columns, anchor.1)
            } else {
                return None;
            };
        }
        let dropped = cell_at(anchor, self.footprint);
        let clear = frame.grid.holds(dropped) && panels.iter().all(|cell| !overlaps(dropped, *cell));
        clear.then_some(anchor)
    }
}

/// Whether two placements share a cell.
fn overlaps(first: CellPlacement, second: CellPlacement) -> bool {
    first.column < second.column + second.columns
        && second.column < first.column + first.columns
        && first.row < second.row + second.rows
        && second.row < first.row + first.rows
}
