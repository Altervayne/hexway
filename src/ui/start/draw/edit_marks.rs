//! Edit mode's marks on each tile: a thin frame inside it, a remove button
//! over its top-right corner (none on a `config.ini` launcher's tile), a size
//! handle in its bottom-right corner on every size but small, and a ring on a
//! picked tile. The buttons answer the pointer above the tile under them.

// -- Crate Imports --
use crate::config::{BarStyle, StartItem, TileSize};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape};
use crate::ui::glyphs::glyph_edit;
use crate::ui::start::{Start, Target};

/// The remove button: 20 across, its corner 6 past the tile's.
const BADGE: f32 = 20.0;
const BADGE_OUT: f32 = 6.0;
/// The remove button answers a 28 square around it.
const BADGE_HIT: f32 = 28.0;
/// The size handle answers a 20 square in the tile's corner.
const HANDLE_HIT: f32 = 20.0;

/// The remove button's box for a tile in `bounds`.
fn badge_box(bounds: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: bounds.right - BADGE + BADGE_OUT,
        top: bounds.top - BADGE_OUT,
        right: bounds.right + BADGE_OUT,
        bottom: bounds.top - BADGE_OUT + BADGE,
    }
}

fn removable(item: &StartItem) -> bool {
    !matches!(item, StartItem::Tile(tile) if tile.locked)
}

impl Start {
    /// The marks of the tile `index`, drawn in `bounds`.
    pub(super) fn draw_edit_marks(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        item: &StartItem,
        bounds: LogicalRect,
        index: usize,
    ) -> Result<(), RenderError> {
        let shape = self.tile_shape(bounds, item.size());
        context.outline_shape(&shape, palette.stroke_strong)?;
        if self.arrange.selection.contains(&index) {
            let inner = LogicalRect {
                left: bounds.left + 1.0,
                top: bounds.top + 1.0,
                right: bounds.right - 1.0,
                bottom: bounds.bottom - 1.0,
            };
            context.stroke_shape(
                &self.tile_shape(inner, item.size()),
                2.0,
                palette.text_primary,
            )?;
        }
        if removable(item) {
            let badge = badge_box(bounds);
            let plate = match self.style {
                BarStyle::Premium => Shape::RoundedRect {
                    bounds: badge,
                    radius: BADGE / 2.0,
                },
                BarStyle::Console => Shape::RoundedRect {
                    bounds: badge,
                    radius: 2.0,
                },
            };
            context.fill_shape(&plate, Fill::Solid(palette.surface_control))?;
            context.outline_shape(&plate, palette.stroke_strong)?;
            let glyph_box = LogicalRect {
                left: badge.left + 5.0,
                top: badge.top + 5.0,
                right: badge.right - 5.0,
                bottom: badge.bottom - 5.0,
            };
            context.stroke_glyph(
                &glyph_edit::CLOSE,
                glyph_box,
                palette.text_secondary,
                self.finish(),
            )?;
        }
        if item.size() != TileSize::Small {
            let pixel = context.dpi_scale().device_pixel();
            let corner_x = bounds.right - 4.0;
            let corner_y = bounds.bottom - 4.0;
            let across = LogicalRect {
                left: corner_x - 8.0,
                top: corner_y - pixel,
                right: corner_x,
                bottom: corner_y,
            };
            let down = LogicalRect {
                left: corner_x - pixel,
                top: corner_y - 8.0,
                right: corner_x,
                bottom: corner_y,
            };
            context.fill_rect(across, palette.text_secondary)?;
            context.fill_rect(down, palette.text_secondary)?;
        }
        Ok(())
    }

    /// The remove buttons and size handles, for the pointer.
    pub(super) fn record_edit_mark_hits(
        &mut self,
        places: &[(usize, LogicalRect)],
        body: LogicalRect,
    ) {
        for (index, bounds) in places {
            if bounds.top >= body.bottom {
                continue;
            }
            let Some(item) = self.current_items().get(*index) else {
                continue;
            };
            let (size, can_remove) = (item.size(), removable(item));
            if size != TileSize::Small {
                let handle = LogicalRect {
                    left: bounds.right - HANDLE_HIT,
                    top: bounds.bottom - HANDLE_HIT,
                    ..*bounds
                };
                self.hits.push((handle, Target::ResizeHandle(*index)));
            }
            if can_remove {
                let badge = badge_box(*bounds);
                let (center_x, center_y) = (
                    (badge.left + badge.right) / 2.0,
                    (badge.top + badge.bottom) / 2.0,
                );
                let hit = LogicalRect {
                    left: center_x - BADGE_HIT / 2.0,
                    top: center_y - BADGE_HIT / 2.0,
                    right: center_x + BADGE_HIT / 2.0,
                    bottom: center_y + BADGE_HIT / 2.0,
                };
                self.hits.push((hit, Target::RemoveBadge(*index)));
            }
        }
    }
}
