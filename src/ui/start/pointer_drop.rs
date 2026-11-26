//! How a drag ends: the release makes one layout edit (a place on the page or
//! on another page's first free cell, a place in a tab, into a group, a
//! merge, a new size), or the tile flies home, saying why when the page had
//! no room for it or a group cannot hold it; over the side panel it is copied
//! there and flies home (`side::seam`). A cancel shows again the tab a hold
//! on a pill switched from.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::drag::{DragDrop, DragSource, FLIGHT, Spot};
use super::edit::Flight;
use super::start_copy::{GROUPS_HOLD_TILES, NO_ROOM};
use super::{Start, StartOutcome};
use crate::config::{ItemAddress, LayoutEdit, StartItem, first_free};
use crate::render::LogicalPoint;

impl Start {
    /// The release that ends a drag: the edit it makes, if any.
    pub(super) fn drag_released(
        &mut self,
        position: LogicalPoint,
        now: Instant,
    ) -> Option<StartOutcome> {
        // Over the side panel a tile is copied there, and flies home.
        if let Some(aim) = self.arrange.side_aim.take() {
            return Some(self.release_on_side(aim, now));
        }
        let mut session = self.arrange.drag.take()?;
        self.arrange.press = None;
        let drop = session.release(&self.drag_frame(), position, now);
        let edit = match self.drop_edit(drop, session.item.clone(), session.footprint) {
            Ok(edit) => edit,
            Err(said) => {
                self.arrange.drag = Some(session);
                self.cancel_drag(now);
                if let Some(said) = said {
                    self.say(said, now);
                }
                return Some(StartOutcome::redraw(true));
            }
        };
        if self.page >= self.layout.pages.len() {
            self.page = self.layout.pages.len().saturating_sub(1);
        }
        self.group_drag_ended();
        self.motion.page_changed_in_place();
        Some(match edit {
            Some(edit) => StartOutcome::action(super::StartAction::Edit(edit)),
            None => StartOutcome::redraw(true),
        })
    }

    /// The edit `drop` makes of `item`, which takes `footprint`, or the
    /// reason, if any, it flies home.
    fn drop_edit(
        &mut self,
        drop: DragDrop,
        item: ItemAddress,
        footprint: (u32, u32),
    ) -> Result<Option<LayoutEdit>, Option<String>> {
        Ok(Some(match drop {
            DragDrop::Nothing => return Ok(None),
            DragDrop::Cancel => return Err(None),
            DragDrop::Refused => return Err(Some(self.text(NO_ROOM).to_owned())),
            DragDrop::IntoFolder { .. } if !self.is_tile_at(&item) => {
                return Err(Some(self.text(GROUPS_HOLD_TILES).to_owned()));
            }
            DragDrop::Place { page, cell } => LayoutEdit::Place {
                item,
                page,
                cell: Some(cell),
            },
            DragDrop::ToPage(page) => LayoutEdit::Place { item, page, cell: None },
            DragDrop::IntoTab { panel, tab, cell } => {
                let tab_address = self.tab_address(panel, tab).ok_or(None)?;
                // An item of that tab dropped on its own pill leaves its cell.
                let own = item
                    .tab
                    .filter(|spot| item.page == self.page && item.index == panel && spot.tab == tab)
                    .filter(|_| item.folder_index.is_none())
                    .map(|spot| spot.index);
                let shown = self.panel_at(panel).and_then(|shown| Some((shown.grid(), shown.tabs.get(tab)?)));
                let room = shown.is_some_and(|(grid, held)| {
                    let cells: Vec<_> = held.cells.iter().enumerate().filter(|(at, _)| Some(*at) != own).map(|(_, cell)| *cell).collect();
                    first_free(grid, &cells, footprint).is_some()
                });
                if cell.is_none() && !room {
                    return Err(Some(self.text(NO_ROOM).to_owned()));
                }
                self.show_tab(panel, tab);
                LayoutEdit::PlaceInTab {
                    item,
                    tab: tab_address,
                    cell,
                }
            }
            DragDrop::IntoFolder { folder, index } => LayoutEdit::MoveIntoFolder {
                item,
                folder: self.spot_address(folder).ok_or(None)?,
                index,
            },
            DragDrop::Merge(spot) => {
                let target = self.spot_address(spot).ok_or(None)?;
                match self.spot_item(spot) {
                    Some(StartItem::Folder { .. }) => LayoutEdit::MoveIntoFolder {
                        item,
                        folder: target,
                        index: None,
                    },
                    Some(StartItem::Tile(_)) => LayoutEdit::MakeFolder { target, dragged: item },
                    Some(StartItem::Label(_) | StartItem::Panel(_)) | None => return Ok(None),
                }
            }
            DragDrop::Resize(size) => {
                if self.addressed_item(&item).is_some_and(|found| found.footprint() == size) {
                    return Ok(None);
                }
                LayoutEdit::Resize { item, size }
            }
        }))
    }

    /// Whether `item` is a tile: one in a group always is.
    fn is_tile_at(&self, item: &ItemAddress) -> bool {
        item.folder_index.is_some() || matches!(self.addressed_item(item), Some(StartItem::Tile(_)))
    }

    /// End the drag where it is: the tile flies home to its own page, and
    /// nothing changes.
    pub(super) fn cancel_drag(&mut self, now: Instant) {
        self.arrange.press = None;
        self.arrange.side_aim = None;
        let Some(session) = self.arrange.drag.take() else {
            return;
        };
        if let Some((panel, tab)) = &session.switched_from {
            self.show_tab_again(panel, *tab);
        }
        if session.source != DragSource::Resize {
            if session.item.page != self.page && session.item.page < self.layout.pages.len() {
                let forward = session.item.page > self.page;
                self.page = session.item.page;
                self.motion.page_flipped(forward);
            }
            let item = self.addressed_item(&session.item).cloned();
            let lifted = session.lifted_rect((session.origin.width(), session.origin.height()));
            let home = match (session.source, self.arrange.folder) {
                (DragSource::Folder, None) => {
                    let folder = Spot {
                        index: session.item.index,
                        inner: session.item.tab.map(|spot| spot.index),
                    };
                    self.spot_place(folder).unwrap_or(session.origin)
                }
                _ => session.origin,
            };
            let flown = match (item, session.item.folder_index) {
                (Some(StartItem::Folder { tiles, .. }), Some(inner)) => {
                    tiles.get(inner).cloned().map(StartItem::Tile)
                }
                (item, _) => item,
            };
            if let Some(item) = flown {
                let generation = self
                    .arrange
                    .flight
                    .as_ref()
                    .map_or(0, |flight| flight.generation)
                    + 1;
                self.arrange.flight = Some(Flight {
                    item,
                    from: lifted,
                    to: home,
                    until: now + FLIGHT,
                    generation,
                });
                self.motion.flight_started = true;
            }
        }
        if self.page >= self.layout.pages.len() {
            self.page = self.layout.pages.len().saturating_sub(1);
        }
        self.group_drag_ended();
        self.motion.page_changed_in_place();
    }

    /// The open group's panel after a drag ends: its tiles stop sliding
    /// around the gap, which closes, and it draws again.
    fn group_drag_ended(&mut self) {
        self.motion.end_group_reflow();
        if self.arrange.folder.is_some() {
            self.motion.overlay_changed(false);
        }
    }
}
