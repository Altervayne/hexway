//! Edit mode's marks on each item: a thin frame inside a tile or a group (a
//! label outlines its own cells), a remove button over its top-right corner
//! (none on a `config.ini` launcher's tile), the corner L of its size handle
//! on every item but a small tile, a group of one cell included, and a ring
//! on a picked tile. The buttons answer the pointer above the item under
//! them: the L its own arms and 4 DIP more to the corner, so a one-cell
//! group's centre still moves it, and the remove button only inside the
//! circle it draws.

// -- Crate Imports --
use crate::config::{BarStyle, StartItem, TileSize};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape};
use crate::ui::glyphs::glyph_edit;
use crate::ui::start::tiles::plate_of;
use crate::ui::start::{Start, Target};

/// The remove button: 20 across, its corner 6 past the tile's.
const BADGE: f32 = 20.0;
const BADGE_OUT: f32 = 6.0;
/// The size handle's L: its arms, how far in from the corner, and the
/// square it answers in that corner.
const HANDLE_ARM: f32 = 8.0;
const HANDLE_IN: f32 = 4.0;
const HANDLE_HIT: f32 = HANDLE_ARM + HANDLE_IN;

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

/// Whether `item` has a size handle: every item but a small tile.
fn resizable(item: &StartItem) -> bool {
    !matches!(item, StartItem::Tile(tile) if tile.size == TileSize::Small)
}

/// Whether `point` is inside the remove button `badge` draws: its circle on
/// premium, its rounded square on console.
pub(in crate::ui::start) fn on_badge(style: BarStyle, badge: LogicalRect, point: LogicalPoint) -> bool {
    match style {
        BarStyle::Premium => {
            let (center_x, center_y) = ((badge.left + badge.right) / 2.0, (badge.top + badge.bottom) / 2.0);
            (point.x - center_x).hypot(point.y - center_y) <= BADGE / 2.0
        }
        BarStyle::Console => badge.contains(point),
    }
}

impl Start {
    /// The marks of the item `index`, drawn in `bounds`.
    pub(super) fn draw_edit_marks(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        item: &StartItem,
        bounds: LogicalRect,
        index: usize,
    ) -> Result<(), RenderError> {
        let size = plate_of(item);
        if !matches!(item, StartItem::Label(_)) {
            context.outline_shape(&self.tile_shape(bounds, size), palette.stroke_strong)?;
        }
        if self.arrange.selection.contains(&index) {
            let inner = LogicalRect {
                left: bounds.left + 1.0,
                top: bounds.top + 1.0,
                right: bounds.right - 1.0,
                bottom: bounds.bottom - 1.0,
            };
            context.stroke_shape(&self.tile_shape(inner, size), 2.0, palette.text_primary)?;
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
        if resizable(item) {
            let pixel = context.dpi_scale().device_pixel();
            let corner_x = bounds.right - HANDLE_IN;
            let corner_y = bounds.bottom - HANDLE_IN;
            let across = LogicalRect {
                left: corner_x - HANDLE_ARM,
                top: corner_y - pixel,
                right: corner_x,
                bottom: corner_y,
            };
            let down = LogicalRect {
                left: corner_x - pixel,
                top: corner_y - HANDLE_ARM,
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
            let (has_handle, can_remove) = (resizable(item), removable(item));
            if has_handle {
                let handle = LogicalRect {
                    left: bounds.right - HANDLE_HIT,
                    top: bounds.bottom - HANDLE_HIT,
                    ..*bounds
                };
                self.hits.push((handle, Target::ResizeHandle(*index)));
            }
            if can_remove {
                // The pointer test narrows the box to the circle drawn in it.
                self.hits.push((badge_box(*bounds), Target::RemoveBadge(*index)));
            }
        }
    }
}
