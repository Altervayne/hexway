//! Drags across the seam between the grid and the side panel. A tile dragged
//! over the panel aims at the place its copy would take, the insertion line
//! there and "Add to the side panel" under it; a group, a label or a tab
//! panel, a `config.ini` launcher, an action that ends the session, a tile
//! the panel shows already, and a full row refuse in words as soon as they
//! are over it. Its release copies it into the panel and the tile flies
//! home, so nothing leaves the grid. The cue under the pointer says what a
//! drag across the seam does: the copy, a panel item's "Pin to Start" over
//! the grid (with "no room" over cells taken), or a refusal under what it
//! holds.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::drag::{SideDrop, side_drop_at};
use crate::config::{SideSpot, StartItem, StartTile, TileTarget, ends_session};
use crate::locale::TextKey;
use crate::render::LogicalPoint;
use crate::ui::start::drag::DragSource;
use crate::ui::start::layers_cue::{TWO_LINE_CUE, cue_top};
use crate::ui::start::start_copy::{ENDS_SESSION, GRID_ONLY, HELD, LAUNCHER_STAYS, NO_ROOM, ROW_FULL};
use crate::ui::start::start_menu_copy::{ADD_TO_SIDE, PIN_TO_START};
use crate::ui::start::tiles::box_size;
use crate::ui::start::{SideAction, Start, StartAction, StartOutcome, Target};

/// What a tile dragged over the side panel aims at: where its copy lands,
/// and why it is refused when it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::start) struct SideAim {
    pub(in crate::ui::start) drop: Option<SideDrop>,
    pub(in crate::ui::start) refused: Option<TextKey>,
}

/// The cue under a drag across the seam: its middle and its top, its words,
/// and why it is refused under them.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::start) struct SideCue {
    pub(in crate::ui::start) centre: f32,
    pub(in crate::ui::start) top: f32,
    pub(in crate::ui::start) words: String,
    pub(in crate::ui::start) refusal: Option<&'static str>,
}

impl Start {
    /// Aim a tile dragged to `position` at the side panel while it is over
    /// it, unless `config.ini` sets the panel.
    pub(in crate::ui::start) fn aim_tile_at_side(&mut self, position: LogicalPoint) {
        let side = self.geometry().side;
        let lifted = self.arrange.drag.as_ref().is_some_and(|drag| drag.source != DragSource::Resize);
        if !lifted || self.runs.commands.side_locked || !side.contains(position) {
            self.arrange.side_aim = None;
            return;
        }
        let drop = side_drop_at(&self.runs.commands.side, &self.side_layout(), (position, side.left), (true, None));
        let refused = match self.dragged_tile() {
            None => Some(GRID_ONLY),
            Some(tile) => self.copy_refusal(&tile).or(matches!(drop, Some(SideDrop::Full(_))).then_some(ROW_FULL)),
        };
        // A tile that runs nothing aims at nothing; a refusal shows no line.
        let runs = self.dragged_tile().is_none_or(|tile| tile.target.is_some());
        let drop = drop.filter(|_| runs && (refused.is_none() || refused == Some(ROW_FULL)));
        self.arrange.side_aim = Some(SideAim { drop, refused });
    }

    /// Why `tile` cannot be copied into the panel, said as it is dragged
    /// over it: a `config.ini` launcher, an action that ends the session,
    /// or what the panel shows already.
    fn copy_refusal(&self, tile: &StartTile) -> Option<TextKey> {
        match &tile.target {
            _ if tile.locked => Some(LAUNCHER_STAYS),
            Some(TileTarget::Launcher(_)) => Some(LAUNCHER_STAYS),
            Some(TileTarget::Builtin(token)) if ends_session(token) => Some(ENDS_SESSION),
            Some(target) if self.runs.commands.side_held.contains(target) => Some(HELD),
            _ => None,
        }
    }

    /// The tile a drag holds: on the page, in a tab or in a group; `None`
    /// for a group, a label or a tab panel, which stay on the grid.
    fn dragged_tile(&self) -> Option<StartTile> {
        let drag = self.arrange.drag.as_ref()?;
        match (self.addressed_item(&drag.item)?, drag.item.folder_index) {
            (StartItem::Folder { tiles, .. }, Some(inner)) => tiles.get(inner).cloned(),
            (StartItem::Tile(tile), None) => Some(tile.clone()),
            _ => None,
        }
    }

    /// A release over the side panel: the tile flies home, its copy landing
    /// where the line showed; a refusal changes nothing.
    pub(in crate::ui::start) fn release_on_side(&mut self, aim: SideAim, now: Instant) -> StartOutcome {
        let tile = self.dragged_tile();
        self.cancel_drag(now);
        let spot = match aim.drop.filter(|_| aim.refused.is_none()) {
            Some(SideDrop::Between { index, .. }) => Some(SideSpot::Between(index)),
            Some(SideDrop::InRow { row, position }) => Some(SideSpot::InRow { row, position }),
            _ => None,
        };
        let copy = spot.zip(tile).and_then(|(spot, tile)| {
            let target = tile.target?;
            Some(SideAction::Copy { target, name: tile.label, spot })
        });
        StartOutcome {
            redraw: true,
            action: copy.map_or(StartAction::None, StartAction::SidePanel),
            deadline: self.deadline(),
        }
    }

    /// The cue under a drag across the seam: a tile's copy over the panel,
    /// under the lifted tile; a panel item's pin over the grid, or its
    /// refusal over a full row, under the pointer.
    pub(in crate::ui::start) fn side_cue(&self) -> Option<SideCue> {
        let height = self.size.height;
        let aimed = self.arrange.side_aim.filter(|aim| aim.drop.is_some() || aim.refused.is_some());
        if let (Some(aim), Some(drag)) = (aimed, self.arrange.drag.as_ref()) {
            let lifted = drag.lifted_rect(box_size(drag.footprint));
            let under = lifted.bottom + 6.0;
            let top = if under + TWO_LINE_CUE <= height - 8.0 { under } else { (lifted.top - 6.0 - TWO_LINE_CUE).max(8.0) };
            let refusal = aim.refused.map(|key| self.text(key));
            let words = self.text(ADD_TO_SIDE).to_owned();
            return Some(SideCue { centre: drag.pointer.x, top, words, refusal });
        }
        let drag = self.arrange.side_drag?;
        let (words, refusal) = match drag.drop? {
            SideDrop::Grid { cell } => {
                let room = self.pin_fits(cell);
                (self.text(PIN_TO_START).to_owned(), (!room).then(|| self.text(NO_ROOM)))
            }
            SideDrop::Full(_) => {
                let control = match drag.held.entry {
                    Some(entry) => Target::SideIcon(drag.held.index, entry),
                    None => Target::SideItem(drag.held.index),
                };
                (self.side_face(&self.side_target(control)?)?.label, Some(self.text(ROW_FULL)))
            }
            _ => return None,
        };
        let top = cue_top(drag.pointer.y, height);
        Some(SideCue { centre: drag.pointer.x, top, words, refusal })
    }
}
