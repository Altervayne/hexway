//! The page of tiles, painted into the page layer. Each tile draws its plate,
//! its icon box, its name and, wide, its line, laid out per size; a tile that
//! cannot open dims its icon and says why; a `config.ini` launcher's tile wears
//! a small lock. Icons from the app list arrive with it: until then an app
//! shows its initial on a plate.

// -- Crate Imports --
use crate::config::{BarStyle, StartItem, StartTile, TileSize};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::glyphs::glyph_set;
use crate::ui::start::geometry::StartGeometry;
use crate::ui::start::tiles::{is_shown, placements, tile_glyph, tile_line, tile_problem};
use crate::ui::start::{Start, Target};

/// A box at `(x, y)` in `tile`, `size` square.
pub(super) fn square(tile: LogicalRect, x: f32, y: f32, size: f32) -> LogicalRect {
    LogicalRect {
        left: tile.left + x,
        top: tile.top + y,
        right: tile.left + x + size,
        bottom: tile.top + y + size,
    }
}

/// A text line at `(x, y)` in `tile`, `width` wide and `height` tall.
pub(super) fn line(tile: LogicalRect, x: f32, y: f32, width: f32, height: f32) -> LogicalRect {
    LogicalRect {
        left: tile.left + x,
        top: tile.top + y,
        right: tile.left + x + width,
        bottom: tile.top + y + height,
    }
}

impl Start {
    /// Paint the current page.
    pub(super) fn draw_page(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let body = StartGeometry::of(self.size).body;
        let Some(page) = self.layout.pages.get(self.page) else {
            return Ok(());
        };
        let page = page.clone();
        if page.items.is_empty() {
            return self.draw_empty_page(context, palette, body);
        }
        let clip = LogicalRect {
            left: body.left - 8.0,
            top: body.top - 8.0,
            right: body.right + 8.0,
            bottom: body.bottom,
        };
        context.with_clip(clip, |context| {
            for (index, (item, placed)) in page.items.iter().zip(placements(&page)).enumerate() {
                if !is_shown(placed, body) {
                    continue;
                }
                let bounds = placed.bounds(body.left, body.top);
                self.draw_item(context, palette, item, bounds, Target::Tile(index))?;
            }
            Ok(())
        })
    }

    fn draw_item(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        item: &StartItem,
        bounds: LogicalRect,
        target: Target,
    ) -> Result<(), RenderError> {
        let size = item.size();
        let console = self.style == BarStyle::Console;
        let shape = match (console, size) {
            (false, TileSize::Small) => Shape::RoundedRect {
                bounds,
                radius: 6.0,
            },
            (false, _) => Shape::RoundedRect {
                bounds,
                radius: 8.0,
            },
            (true, TileSize::Small) => Shape::Chamfer { bounds, cut: 4.0 },
            (true, _) => Shape::Chamfer { bounds, cut: 8.0 },
        };
        let pressed = self.pressed == Some(target);
        let rest = if console {
            palette.surface_raised
        } else {
            palette.plate_rest
        };
        let fill = if pressed { palette.plate_pressed } else { rest };
        context.fill_shape(&shape, Fill::Solid(fill))?;
        if console {
            let hovered = self.hover == Some(target);
            let frame = if pressed || hovered {
                palette.stroke_strong
            } else {
                palette.stroke_subtle
            };
            context.outline_shape(&shape, frame)?;
        }
        match item {
            StartItem::Tile(tile) => self.draw_tile(context, palette, tile, bounds)?,
            StartItem::Folder { name, size, tiles } => {
                self.draw_folder(context, palette, name, *size, tiles, bounds)?
            }
        }
        if self.focus == Some(target) {
            let radius = if size == TileSize::Small { 6.0 } else { 8.0 };
            self.draw_focus(context, palette, bounds, radius)?;
        }
        Ok(())
    }

    fn draw_tile(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        tile: &StartTile,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let problem = tile_problem(tile, &self.statuses);
        let name_color = if problem.is_some() {
            palette.text_disabled
        } else {
            palette.text_primary
        };
        let icon_alpha = if problem.is_some() { 0.4 } else { 1.0 };
        let glyph = tile_glyph(tile);
        let label = tile.label.as_str();
        match tile.size {
            TileSize::Small => {
                self.draw_icon(
                    context,
                    palette,
                    glyph,
                    square(bounds, 8.0, 8.0, 24.0),
                    icon_alpha,
                )?;
            }
            TileSize::Medium if problem.is_some() => {
                self.draw_icon(
                    context,
                    palette,
                    glyph,
                    square(bounds, 28.0, 12.0, 32.0),
                    icon_alpha,
                )?;
                context.draw_text(
                    label,
                    TextStyle::Caption,
                    line(bounds, 6.0, 46.0, 76.0, 16.0),
                    name_color,
                    TextAlignment::Center,
                )?;
                let status = self.styled(problem.unwrap_or_default());
                context.draw_text(
                    &status,
                    TextStyle::Label,
                    line(bounds, 6.0, 62.0, 76.0, 14.0),
                    palette.text_tertiary,
                    TextAlignment::Center,
                )?;
            }
            TileSize::Medium => {
                self.draw_icon(
                    context,
                    palette,
                    glyph,
                    square(bounds, 28.0, 16.0, 32.0),
                    icon_alpha,
                )?;
                context.draw_text(
                    label,
                    TextStyle::Caption,
                    line(bounds, 6.0, 58.0, 76.0, 16.0),
                    name_color,
                    TextAlignment::Center,
                )?;
            }
            TileSize::Wide => {
                self.draw_icon(
                    context,
                    palette,
                    glyph,
                    square(bounds, 16.0, 16.0, 32.0),
                    icon_alpha,
                )?;
                context.draw_text(
                    label,
                    TextStyle::BodyStrong,
                    line(bounds, 60.0, 16.0, 112.0, 20.0),
                    name_color,
                    TextAlignment::Leading,
                )?;
                let subtitle = problem.map_or_else(|| tile_line(tile), str::to_owned);
                context.draw_text(
                    &subtitle,
                    TextStyle::Caption,
                    line(bounds, 60.0, 38.0, 108.0, 16.0),
                    palette.text_secondary,
                    TextAlignment::Leading,
                )?;
            }
            TileSize::Large => {
                self.draw_icon(
                    context,
                    palette,
                    glyph,
                    square(bounds, 16.0, 16.0, 24.0),
                    icon_alpha,
                )?;
                context.draw_text(
                    label,
                    TextStyle::BodyStrong,
                    line(bounds, 48.0, 18.0, 124.0, 20.0),
                    name_color,
                    TextAlignment::Leading,
                )?;
                self.draw_icon(
                    context,
                    palette,
                    glyph,
                    square(bounds, 68.0, 72.0, 48.0),
                    icon_alpha,
                )?;
                if let Some(problem) = problem {
                    let status = self.styled(problem);
                    let status_line = line(bounds, 16.0, bounds.height() - 32.0, 152.0, 16.0);
                    context.draw_text(
                        &status,
                        TextStyle::Label,
                        status_line,
                        palette.text_tertiary,
                        TextAlignment::Center,
                    )?;
                }
            }
        }
        if tile.locked {
            let lock = LogicalRect {
                left: bounds.left + 4.0,
                top: bounds.bottom - 16.0,
                right: bounds.left + 16.0,
                bottom: bounds.bottom - 4.0,
            };
            context.stroke_glyph(&glyph_set::LOCK, lock, palette.stroke_strong, self.finish())?;
        }
        Ok(())
    }
}
