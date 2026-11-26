//! The open folder's panel, painted into the overlay layer above the dimmed
//! page: a raised plate with its shadow, the folder's name (a click renames
//! it) and how many apps it holds, and its tiles, clipped as they scroll, in
//! their ordered flow, or, empty, how to fill it; a drag into it shows the
//! ghost and an insertion marker where the tile goes in, the tiles around it
//! sliding aside in their own layers when wholly in view, the others moving
//! at once.
//! The dimmed page around it answers a click by closing it.

// -- Crate Imports --
use crate::config::{BarStyle, StartItem};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::start::folder_panel::FOLDER_BODY_TOP;
use crate::ui::start::geometry::SEARCH_HEIGHT;
use crate::ui::start::start_copy::{EMPTY_GROUP, FOLDER_APPS};
use crate::ui::start::{Start, Target};

impl Start {
    /// The scrim's area: the grid column, from below the search row to the
    /// page bar.
    pub(in crate::ui::start) fn scrim_rect(&self) -> LogicalRect {
        let geometry = self.geometry();
        LogicalRect {
            top: SEARCH_HEIGHT,
            bottom: geometry.bar.top,
            ..geometry.column
        }
    }

    /// The scrim, the panel, its name and its tiles, for the pointer.
    pub(in crate::ui::start) fn record_folder_hits(&mut self) {
        let Some(panel) = self.folder_panel_rect() else {
            return;
        };
        let Some(StartItem::Folder { tiles, .. }) = self.open_folder_item() else {
            return;
        };
        let count = tiles.len();
        self.hits.push((self.scrim_rect(), Target::Scrim));
        self.hits.push((panel, Target::Plate));
        let name = LogicalRect {
            left: panel.left + 8.0,
            top: panel.top + 8.0,
            right: panel.right - 72.0,
            bottom: panel.top + 40.0,
        };
        self.hits.push((name, Target::FolderName));
        let Some(body) = self.folder_body_rect() else {
            return;
        };
        for index in 0..count {
            let Some(bounds) = self.folder_item_rect(index) else {
                continue;
            };
            if !self.folder_slot_shown(bounds) {
                continue;
            }
            let visible = LogicalRect {
                top: bounds.top.max(body.top),
                bottom: bounds.bottom.min(body.bottom),
                ..bounds
            };
            self.hits.push((visible, Target::FolderItem(index)));
        }
    }

    /// Paint the open folder's panel.
    pub(super) fn draw_folder_panel(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let (Some(panel), Some(StartItem::Folder { name, tiles, .. })) =
            (self.folder_panel_rect(), self.open_folder_item())
        else {
            return Ok(());
        };
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds: panel,
                radius: 12.0,
            },
            BarStyle::Console => Shape::Chamfer {
                bounds: panel,
                cut: 12.0,
            },
        };
        context.draw_shadow(
            &[shape],
            Shadow {
                offset: LogicalPoint { x: 0.0, y: 12.0 },
                blur: 32.0,
                color: palette.shadow_key,
            },
        )?;
        context.fill_shape(&shape, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&shape, palette.stroke_subtle)?;
        if !self.renaming_open_folder() {
            let title = LogicalRect {
                left: panel.left + 16.0,
                top: panel.top + 14.0,
                right: panel.right - 72.0,
                bottom: panel.top + 34.0,
            };
            context.draw_text(
                name,
                TextStyle::BodyStrong,
                title,
                palette.text_primary,
                TextAlignment::Leading,
            )?;
        }
        let count = self.catalog.count(FOLDER_APPS, tiles.len(), []);
        let count_box = LogicalRect {
            left: panel.right - 120.0,
            top: panel.top + 14.0,
            right: panel.right - 16.0,
            bottom: panel.top + 34.0,
        };
        context.draw_text(
            &count,
            TextStyle::Caption,
            count_box,
            palette.text_tertiary,
            TextAlignment::Trailing,
        )?;
        let Some(body) = self.folder_body_rect() else {
            return Ok(());
        };
        let tiles = tiles.clone();
        let order = self.folder_order(tiles.len());
        if order.is_empty() {
            let rows_top = panel.top + FOLDER_BODY_TOP;
            let line = LogicalRect {
                left: panel.left + 16.0,
                top: rows_top + 36.0,
                right: panel.right - 16.0,
                bottom: rows_top + 52.0,
            };
            let words = self.text(EMPTY_GROUP);
            return context.draw_text(words, TextStyle::Caption, line, palette.text_tertiary, TextAlignment::Center);
        }
        context.with_clip(body, |context| {
            for (slot, entry) in order.iter().enumerate() {
                let Some(bounds) = self.folder_item_rect(slot).filter(|bounds| self.folder_slot_shown(*bounds)) else {
                    continue;
                };
                match entry {
                    // A tile sliding to its slot draws in its own layer.
                    Some(index) if self.motion.reflow.iter().any(|tile| tile.group_tile == Some(*index)) => {}
                    Some(index) => {
                        let tile = StartItem::Tile(tiles[*index].clone());
                        self.draw_item(
                            context,
                            palette,
                            &tile,
                            bounds,
                            Target::FolderItem(*index),
                        )?;
                    }
                    None => {
                        let shape = self.tile_shape(bounds, crate::config::TileSize::Medium);
                        context.fill_shape(&shape, Fill::Solid(palette.accent_wash))?;
                        context.outline_shape(&shape, palette.accent)?;
                        // The insertion marker, on the edge the tile goes in at.
                        let marker = LogicalRect {
                            left: bounds.left - 5.0,
                            top: bounds.top + 4.0,
                            right: bounds.left - 3.0,
                            bottom: bounds.bottom - 4.0,
                        };
                        context.fill_rect(marker, palette.accent)?;
                    }
                }
            }
            Ok(())
        })
    }
}

impl Start {
    /// The open group's tile `index` sliding to `to`, drawn where it lands,
    /// cut to the panel's body.
    pub(super) fn draw_group_reflow_tile(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        to: LogicalRect,
    ) -> Result<(), RenderError> {
        let (Some(StartItem::Folder { tiles, .. }), Some(body)) = (self.open_folder_item(), self.folder_body_rect()) else {
            return Ok(());
        };
        let Some(tile) = tiles.get(index) else {
            return Ok(());
        };
        let tile = StartItem::Tile(tile.clone());
        context.with_clip(body, |context| self.draw_item(context, palette, &tile, to, Target::FolderItem(index)))
    }

    /// The open folder's tiles in the order its slots show them: during a
    /// drag, without the lifted tile, and with the ghost (`None`) where a
    /// release would put it.
    pub(in crate::ui::start) fn folder_order(&self, count: usize) -> Vec<Option<usize>> {
        let mut order: Vec<Option<usize>> = (0..count).map(Some).collect();
        let (Some(drag), Some(open)) = (&self.arrange.drag, self.arrange.folder) else {
            return order;
        };
        let own = self.holds_open_folder(&drag.item) && open.index == drag.item.index;
        if let (true, Some(inner)) = (own, drag.item.folder_index) {
            order.retain(|entry| *entry != Some(inner));
        }
        if drag.target == crate::ui::start::drag::DragTarget::Folder {
            let at = drag.folder_insert.min(order.len());
            order.insert(at, None);
        }
        order
    }
}
