//! What a drag sees of Start and what its dwells do there: the page as the
//! drag aims over it (its tiles, the page dots, an open folder's panel and the
//! approach that keeps a sprung folder open), the dwells that flip a page, add
//! one or spring a folder open, and the lifted tile the drag window shows.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::drag::{DragEffect, DragFrame, DragSource, DragTarget, FolderFrame, on_grid};
use super::edit::{LiftedTile, Rendition};
use super::folder_panel::FOLDER_BODY_TOP;
use super::geometry::StartGeometry;
use super::tiles::box_size;
use super::{Start, Target};
use crate::config::StartItem;
use crate::render::LogicalRect;

impl Start {
    /// Fire the drag's dwells that came due by `now`.
    pub(super) fn advance_drag(&mut self, now: Instant) {
        let Some(mut session) = self.arrange.drag.take() else {
            return;
        };
        let effects = session.advance(&self.drag_frame(), now);
        self.arrange.drag = Some(session);
        if !effects.is_empty() {
            self.apply_drag_effects(effects, now);
            self.motion.page_changed_in_place();
        }
    }

    /// Carry out what the drag asked for, then aim again from where the
    /// pointer rests.
    pub(super) fn apply_drag_effects(&mut self, effects: Vec<DragEffect>, now: Instant) {
        let mut aim_again = false;
        for effect in effects {
            match effect {
                DragEffect::GoToPage { page, at_end } => {
                    self.flip_during_drag(page, at_end);
                    aim_again = true;
                }
                DragEffect::AddPage => {
                    let page = self.layout.pages.len();
                    self.flip_during_drag(page, false);
                    aim_again = true;
                }
                DragEffect::OpenFolder(index) => {
                    self.open_folder(index);
                    aim_again = true;
                }
                DragEffect::MemoryExpired => aim_again = true,
                DragEffect::CloseFolder => {
                    self.arrange.folder = None;
                    self.motion.overlay_changed(false);
                }
                DragEffect::Reflowed => {
                    let before = self
                        .arrange
                        .drag
                        .as_ref()
                        .and_then(|drag| drag.aim.as_ref())
                        .map(|(slots, _)| {
                            let body = StartGeometry::of(self.size).body;
                            slots
                                .iter()
                                .filter_map(|slot| Some((slot.item?, on_grid(slot.rect, body))))
                                .collect::<Vec<_>>()
                        });
                    if let Some(before) = before {
                        self.reflow_from(&before, now);
                    }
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
            }
        }
    }

    /// Show `page` mid-drag; the insertion goes to its end or its start.
    fn flip_during_drag(&mut self, page: usize, at_end: bool) {
        if page == self.page || page >= self.page_count() {
            return;
        }
        let forward = page > self.page;
        self.page = page;
        self.hover = None;
        self.arrange.folder = None;
        self.motion.page_flipped(forward);
        if let Some(mut session) = self.arrange.drag.take() {
            session.insert_index = if at_end {
                session.others(&self.drag_frame()).len()
            } else {
                0
            };
            session.aim = None;
            session.pending = None;
            self.arrange.drag = Some(session);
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
        let box_size = box_size(drag.size);
        let rendition = match drag.target {
            DragTarget::Outside => Rendition::Outside,
            DragTarget::Page if drag.merge.is_some() => Rendition::Merging,
            _ => Rendition::Full,
        };
        let rect = match rendition {
            Rendition::Merging => {
                // Half size, anchored at the grab point.
                let half = (box_size.0 / 2.0, box_size.1 / 2.0);
                let left = (drag.pointer.x - drag.grab.x / 2.0).round();
                let top = (drag.pointer.y - drag.grab.y / 2.0).round();
                LogicalRect {
                    left,
                    top,
                    right: left + half.0,
                    bottom: top + half.1,
                }
            }
            _ => drag.lifted_rect(box_size),
        };
        Some(LiftedTile { rect, rendition })
    }
}
