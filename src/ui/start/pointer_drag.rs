//! The pointer's side of arranging: a primary press on a tile, a group, a
//! label in edit mode, a group's tile or a size handle arms; 8 DIP of movement
//! lifts it into a drag; the drag follows every move and wakes on its
//! deadlines; the release ends it as one layout edit, or sends the tile home,
//! saying why when the page had no room for it. A group's or a label's handle
//! sizes it a cell at a time. A capture lost mid-drag (Alt+Tab, an elevation
//! prompt, a display change) cancels like Esc does.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::drag::{DragDrop, DragSession, DragSource, FLIGHT, LIFT_DISTANCE, Press, PressTarget};
use super::edit::Flight;
use super::start_copy::{GROUPS_HOLD_TILES, NO_ROOM};
use super::{Start, StartAction, StartOutcome, Target};
use super::tiles::plate_of;
use crate::config::{GROUP_FOOTPRINTS, ItemAddress, LABEL_FOOTPRINTS, LayoutEdit, StartItem, TileSize};
use crate::render::LogicalPoint;

impl Start {
    /// A primary press on `target`: arm it when it can lift.
    pub(super) fn arm_press(
        &mut self,
        target: Target,
        position: LogicalPoint,
        touch: bool,
        shift: bool,
        control: bool,
        now: Instant,
    ) {
        let press_target = match target {
            Target::Tile(index) => PressTarget::Tile(index),
            Target::FolderItem(index) => PressTarget::FolderItem(index),
            Target::ResizeHandle(index) => PressTarget::Handle(index),
            _ => return,
        };
        self.arrange.press = Some(Press {
            target: press_target,
            start: position,
            at: now,
            touch,
            shift,
            control,
            moved: false,
            held: false,
        });
    }

    /// The pointer moved with a press armed or a drag under way.
    pub(super) fn drag_moved(
        &mut self,
        position: LogicalPoint,
        now: Instant,
    ) -> Option<StartOutcome> {
        if self.arrange.drag.is_none() {
            let press = self.arrange.press.as_mut()?;
            let distance = (position.x - press.start.x).hypot(position.y - press.start.y);
            if distance < LIFT_DISTANCE || press.moved {
                return Some(StartOutcome::unchanged());
            }
            press.moved = true;
            let press = *press;
            // With Lock Start layout on, a drag outside edit mode does nothing.
            if self.arrange.layout_locked && !self.arrange.editing {
                return Some(StartOutcome::unchanged());
            }
            self.lift(press, position, now)?;
        }
        let before = self.item_places();
        let mut session = self.arrange.drag.take()?;
        let effects = session.update(&self.drag_frame(), position, now);
        self.arrange.drag = Some(session);
        self.apply_drag_effects(effects, &before, now);
        self.motion.page_changed_in_place();
        Some(StartOutcome {
            redraw: true,
            action: StartAction::None,
            deadline: self.deadline(),
        })
    }

    /// Lift what `press` armed on.
    fn lift(&mut self, press: Press, position: LogicalPoint, now: Instant) -> Option<()> {
        let places = self.item_places();
        let place = |index: usize| {
            places
                .iter()
                .find(|(item, _)| *item == index)
                .map(|(_, rect)| *rect)
        };
        let mut freeform = None;
        let (source, address, never_merges, size, origin) = match press.target {
            PressTarget::Tile(index) | PressTarget::Handle(index) => {
                let item = self.current_items().get(index)?;
                let source = match press.target {
                    PressTarget::Handle(_) => DragSource::Resize,
                    _ => DragSource::Page,
                };
                freeform = match item {
                    StartItem::Folder { .. } => Some(GROUP_FOOTPRINTS),
                    StartItem::Label(_) => Some(LABEL_FOOTPRINTS),
                    StartItem::Tile(_) => None,
                };
                (
                    source,
                    self.address_of(index, None)?,
                    freeform.is_some(),
                    plate_of(item),
                    place(index)?,
                )
            }
            PressTarget::FolderItem(inner) => {
                let folder = self.arrange.folder?;
                let origin = self.folder_item_rect(inner)?;
                (
                    DragSource::Folder,
                    self.address_of(folder.index, Some(inner))?,
                    false,
                    TileSize::Medium,
                    origin,
                )
            }
        };
        let footprint = match press.target {
            PressTarget::Tile(index) | PressTarget::Handle(index) => {
                self.current_items().get(index).map(|item| item.footprint().cells())
            }
            PressTarget::FolderItem(_) => None,
        };
        let mut session = DragSession::begin(source, address, never_merges, size, origin, (position, now));
        session.footprint = footprint.unwrap_or(session.footprint);
        session.freeform = freeform;
        self.arrange.drag = Some(session);
        self.arrange.menu = None;
        self.pressed = None;
        self.hover = None;
        Some(())
    }

    /// The release that ends a drag: the edit it makes, if any.
    pub(super) fn drag_released(
        &mut self,
        position: LogicalPoint,
        now: Instant,
    ) -> Option<StartOutcome> {
        let mut session = self.arrange.drag.take()?;
        self.arrange.press = None;
        let frame_page = self.page;
        let drop = session.release(&self.drag_frame(), position, now);
        let item = session.item.clone();
        let address = |index: usize| ItemAddress {
            page: frame_page,
            index,
            folder_index: None,
            record: self
                .current_items()
                .get(index)
                .and_then(|item| item.record().map(str::to_owned)),
        };
        let edit = match drop {
            DragDrop::Nothing => None,
            DragDrop::Cancel => {
                self.arrange.drag = Some(session);
                self.cancel_drag(now);
                return Some(StartOutcome::redraw(true));
            }
            DragDrop::Refused => {
                self.arrange.drag = Some(session);
                self.cancel_drag(now);
                self.say(self.text(NO_ROOM).to_owned(), now);
                return Some(StartOutcome::redraw(true));
            }
            DragDrop::IntoFolder { .. } if !self.is_tile_at(&item) => {
                self.arrange.drag = Some(session);
                self.cancel_drag(now);
                self.say(self.text(GROUPS_HOLD_TILES).to_owned(), now);
                return Some(StartOutcome::redraw(true));
            }
            DragDrop::Place { page, cell } => Some(LayoutEdit::Place {
                item,
                page,
                cell: Some(cell),
            }),
            DragDrop::IntoFolder { folder, index } => Some(LayoutEdit::MoveIntoFolder {
                item,
                folder: address(folder),
                index,
            }),
            DragDrop::Merge(tile) => match self.current_items().get(tile) {
                Some(StartItem::Folder { .. }) => Some(LayoutEdit::MoveIntoFolder {
                    item,
                    folder: address(tile),
                    index: None,
                }),
                Some(StartItem::Tile(_)) => Some(LayoutEdit::MakeFolder {
                    target: address(tile),
                    dragged: item,
                }),
                Some(StartItem::Label(_)) | None => None,
            },
            DragDrop::Resize(size) => {
                let unchanged = self
                    .current_items()
                    .get(item.index)
                    .is_some_and(|found| found.footprint() == size);
                (!unchanged).then_some(LayoutEdit::Resize { item, size })
            }
        };
        if self.page >= self.layout.pages.len() {
            self.page = self.layout.pages.len().saturating_sub(1);
        }
        self.motion.page_changed_in_place();
        Some(match edit {
            Some(edit) => StartOutcome::action(StartAction::Edit(edit)),
            None => StartOutcome::redraw(true),
        })
    }

    /// Whether `item` is a tile: one in a group always is.
    fn is_tile_at(&self, item: &ItemAddress) -> bool {
        item.folder_index.is_some()
            || matches!(
                self.layout.pages.get(item.page).and_then(|page| page.items.get(item.index)),
                Some(StartItem::Tile(_))
            )
    }

    /// End the drag where it is: the tile flies home to its own page, and
    /// nothing changes.
    pub(super) fn cancel_drag(&mut self, now: Instant) {
        self.arrange.press = None;
        let Some(session) = self.arrange.drag.take() else {
            return;
        };
        if session.source != DragSource::Resize {
            if session.item.page != self.page && session.item.page < self.layout.pages.len() {
                let forward = session.item.page > self.page;
                self.page = session.item.page;
                self.motion.page_flipped(forward);
            }
            let item = self
                .layout
                .pages
                .get(session.item.page)
                .and_then(|page| page.items.get(session.item.index))
                .cloned();
            let lifted = session.lifted_rect((session.origin.width(), session.origin.height()));
            let home = match (session.source, self.arrange.folder) {
                (DragSource::Folder, None) => self
                    .item_places()
                    .into_iter()
                    .find(|(index, _)| *index == session.item.index)
                    .map_or(session.origin, |(_, rect)| rect),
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
        self.motion.page_changed_in_place();
    }
}
