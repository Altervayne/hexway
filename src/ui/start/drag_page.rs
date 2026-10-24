//! What a drag sees of Start and what its dwells do there: the page as the
//! drag aims over it (its tiles, the page dots, an open folder's panel and the
//! approach that keeps a sprung folder open, its tab panels, the cells it
//! keeps for its items shown away from it), the dwells that
//! flip a page, add one, spring a folder open or show a tab, and the lifted
//! tile the drag window shows.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::drag::{DragEffect, DragFrame, DragSource, DragTarget, FolderFrame, PanelFrame, Spot};
use super::flow::PITCH;
use super::folder_panel::FOLDER_BODY_TOP;
use super::tiles::box_size;
use super::{Start, Target};
use crate::config::{CellPlacement, StartItem, shown_grid};
use crate::render::LogicalRect;

/// How far under the pointer a lifted tile at half size hangs.
const MERGING_DROP: f32 = 12.0;

/// How a lifted tile shows in the drag window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rendition {
    Full,
    /// Over a merge target once the pointer settles: drawn at half size,
    /// icon only, so the target's ring and preview stay visible.
    Merging,
    /// Outside Start: dimmed.
    Outside,
}

/// The lifted tile, for the drag window: where its box is in Start's DIPs and
/// how it shows, and the cue it shows above it: where the merge target's box
/// sits from the tile's, in whole DIPs, and whether its hold is done.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiftedTile {
    pub rect: LogicalRect,
    pub rendition: Rendition,
    pub cue: Option<(i32, i32, bool)>,
}

impl Start {
    /// Fire the drag's dwells that came due by `now`.
    pub(super) fn advance_drag(&mut self, now: Instant) {
        let Some(mut session) = self.arrange.drag.take() else {
            return;
        };
        let before = self.spot_places();
        let effects = session.advance(&self.drag_frame(), now);
        self.arrange.drag = Some(session);
        if !effects.is_empty() {
            self.apply_drag_effects(effects, &before, now);
            self.motion.page_changed_in_place();
        }
    }

    /// Carry out what the drag asked for, then aim again from where the
    /// pointer rests. The tiles a new plan moves slide from `before`, where
    /// the page drew them.
    pub(super) fn apply_drag_effects(
        &mut self,
        effects: Vec<DragEffect>,
        before: &[(Spot, LogicalRect)],
        now: Instant,
    ) {
        let mut aim_again = false;
        let mut reflowed = false;
        let mut switched = Vec::new();
        for effect in effects {
            match effect {
                DragEffect::GoToPage(page) => {
                    self.flip_during_drag(page);
                    aim_again = true;
                }
                DragEffect::AddPage => {
                    let page = self.layout.pages.len();
                    self.flip_during_drag(page);
                    aim_again = true;
                }
                DragEffect::OpenFolder(spot) => {
                    self.open_folder_at(spot.index, spot.inner);
                    aim_again = true;
                }
                DragEffect::CloseFolder => {
                    self.arrange.folder = None;
                    self.motion.overlay_changed(false);
                }
                DragEffect::Reflowed => reflowed = true,
                DragEffect::ShowTab { panel, tab } => {
                    // A cancel shows again the tab the first hold switched from.
                    let before = self
                        .panel_at(panel)
                        .map(|shown| (shown.record.clone(), self.shown_tab_of(shown)));
                    if let (Some(session), Some(before)) = (self.arrange.drag.as_mut(), before) {
                        session.switched_from.get_or_insert(before);
                    }
                    if self.show_tab(panel, tab) {
                        switched.push(panel);
                    }
                    aim_again = true;
                }
            }
        }
        if aim_again {
            if let Some(mut session) = self.arrange.drag.take() {
                let more = session.aim_in_place(&self.drag_frame(), now);
                self.arrange.drag = Some(session);
                if more.contains(&DragEffect::CloseFolder) {
                    self.arrange.folder = None;
                }
                reflowed |= more.contains(&DragEffect::Reflowed);
            }
        }
        if reflowed {
            // A tab shown in place of another has no items to slide from.
            let kept: Vec<(Spot, LogicalRect)> = before
                .iter()
                .filter(|(spot, _)| spot.inner.is_none() || !switched.contains(&spot.index))
                .copied()
                .collect();
            self.reflow_from(&kept, now);
        }
    }

    /// Show `page` mid-drag; the drop is planned again on it, and a merge
    /// aimed on the page it leaves ends.
    fn flip_during_drag(&mut self, page: usize) {
        if page == self.page || page >= self.page_count() {
            return;
        }
        let forward = page > self.page;
        self.page = page;
        self.hover = None;
        self.arrange.folder = None;
        self.motion.page_flipped(forward);
        if let Some(session) = self.arrange.drag.as_mut() {
            session.plan = None;
            session.merge = None;
            session.spring_at = None;
        }
    }

    /// The page as the drag sees it now.
    pub(super) fn drag_frame(&self) -> DragFrame<'_> {
        let geometry = self.geometry();
        let folder = self.arrange.folder.and_then(|open| {
            let Some(StartItem::Folder { tiles, .. }) = self.open_folder_item() else {
                return None;
            };
            let panel = self.folder_panel_rect()?;
            let tile = self.open_folder_tile()?;
            Some(FolderFrame {
                spot: Spot {
                    index: open.index,
                    inner: open.inner,
                },
                panel,
                body_top: FOLDER_BODY_TOP,
                scroll: open.scroll,
                count: tiles.len(),
                approach: LogicalRect {
                    left: tile.left,
                    top: tile.top.min(panel.top),
                    right: tile.right,
                    bottom: tile.bottom.max(panel.bottom),
                },
            })
        });
        DragFrame {
            size: self.size,
            column: geometry.column,
            body: geometry.body,
            grid: shown_grid(geometry.rows),
            items: self.current_items(),
            cells: self.current_cells(),
            page: self.page,
            page_count: self.page_count(),
            dots: self
                .hits
                .iter()
                .filter_map(|(bounds, target)| match target {
                    Target::PageDot(page) => Some((*bounds, *page)),
                    _ => None,
                })
                .collect(),
            folder,
            panels: self.panel_frames(),
            reserved: self.reserved_homes(geometry.rows),
        }
    }

    /// The cells of the page shown that its items shown away from it keep:
    /// the rows of their homes a screen of `rows` rows shows, each with the
    /// page and the place it shows on.
    pub(super) fn reserved_homes(&self, rows: u32) -> Vec<((usize, usize), CellPlacement)> {
        let homes = self.arrange.homes.iter().enumerate().flat_map(|(page, homes)| {
            homes.iter().enumerate().filter_map(move |(index, home)| Some(((page, index), (*home)?)))
        });
        homes
            .filter(|(_, home)| home.page == self.page && home.row < rows)
            .map(|(shown, home)| {
                let cell = CellPlacement {
                    column: home.column,
                    row: home.row,
                    columns: home.columns,
                    rows: home.rows.min(rows - home.row),
                };
                (shown, cell)
            })
            .collect()
    }

    /// The tab panels as the drag sees them, from their strips as last drawn.
    fn panel_frames(&self) -> Vec<PanelFrame<'_>> {
        self.panels
            .strips
            .iter()
            .filter_map(|(index, strip)| {
                let panel = self.panel_at(*index)?;
                let (items, cells) = self.inner_items(*index);
                Some(PanelFrame {
                    index: *index,
                    shown: self.shown_tab_of(panel),
                    items,
                    cells,
                    grid: panel.grid(),
                    origin: (strip.panel.left, strip.panel.top + PITCH),
                    band: strip.band,
                    well: strip.well,
                    pills: strip.pills.clone(),
                })
            })
            .collect()
    }

    /// The lifted tile, for the drag window.
    pub fn lifted(&self) -> Option<LiftedTile> {
        let drag = self.arrange.drag.as_ref()?;
        if drag.source == DragSource::Resize {
            return None;
        }
        let box_size = box_size(drag.footprint);
        let rendition = match drag.target {
            DragTarget::Outside => Rendition::Outside,
            DragTarget::Page if drag.merge_cue().is_some() && drag.settled => Rendition::Merging,
            _ => Rendition::Full,
        };
        let rect = match rendition {
            Rendition::Merging => {
                // Half size, centred across the pointer and hanging 12 under it,
                // clear of what it aims at.
                let half = (box_size.0 / 2.0, box_size.1 / 2.0);
                let left = (drag.pointer.x - half.0 / 2.0).round();
                let top = (drag.pointer.y + MERGING_DROP).round();
                LogicalRect {
                    left,
                    top,
                    right: left + half.0,
                    bottom: top + half.1,
                }
            }
            _ => drag.lifted_rect(box_size),
        };
        let cue = self.merge_target().map(|(cue, target)| {
            let across = (target.left - rect.left).round() as i32;
            let down = (target.top - rect.top).round() as i32;
            (across, down, cue.ready)
        });
        Some(LiftedTile { rect, rendition, cue })
    }
}
