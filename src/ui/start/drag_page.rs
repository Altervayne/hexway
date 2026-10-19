//! What a drag sees of Start and what its dwells do there: the page as the
//! drag aims over it (its tiles, the page dots, an open folder's panel and the
//! approach that keeps a sprung folder open), the dwells that flip a page, add
//! one or spring a folder open, and the lifted tile the drag window shows.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::drag::{DragEffect, DragFrame, DragSource, DragTarget, FolderFrame};
use super::folder_panel::FOLDER_BODY_TOP;
use super::geometry::StartGeometry;
use super::tiles::box_size;
use super::{Start, Target};
use crate::config::StartItem;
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
        let before = self.item_places();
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
        before: &[(usize, LogicalRect)],
        now: Instant,
    ) {
        let mut aim_again = false;
        let mut reflowed = false;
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
                DragEffect::OpenFolder(index) => {
                    self.open_folder(index);
                    aim_again = true;
                }
                DragEffect::CloseFolder => {
                    self.arrange.folder = None;
                    self.motion.overlay_changed(false);
                }
                DragEffect::Reflowed => reflowed = true,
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
            self.reflow_from(before, now);
        }
    }

    /// Show `page` mid-drag; the drop is planned again on it.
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
        }
    }

    /// The page as the drag sees it now.
    pub(super) fn drag_frame(&self) -> DragFrame<'_> {
        let body = StartGeometry::of(self.size).body;
        let folder = self.arrange.folder.and_then(|open| {
            let Some(StartItem::Folder { tiles, .. }) = self.current_items().get(open.index) else {
                return None;
            };
            let panel = self.folder_panel_rect()?;
            let tile = self
                .item_places()
                .into_iter()
                .find(|(index, _)| *index == open.index)?
                .1;
            Some(FolderFrame {
                index: open.index,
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
            body,
            items: self.current_items(),
            cells: self.current_cells(),
            page: self.page,
            page_count: self.page_count(),
            edit: self.arrange.editing,
            dots: self
                .hits
                .iter()
                .filter_map(|(bounds, target)| match target {
                    Target::PageDot(page) => Some((*bounds, *page)),
                    _ => None,
                })
                .collect(),
            folder,
        }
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
