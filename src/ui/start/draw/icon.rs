//! The icon box and the small things drawn from it: an app's initial or a
//! glyph on a plate, a folder's grid of its first tiles, and the empty page.

// -- Crate Imports --
use super::tile::{line, square};
use crate::config::{BarStyle, StartTile, TileSize};
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::start::Start;
use crate::ui::start::tiles::{TileGlyph, tile_glyph};

impl Start {
    pub(super) fn draw_folder(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        name: &str,
        size: TileSize,
        tiles: &[StartTile],
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let (cells, icon, gap, origin_x, origin_y, columns) = match size {
            TileSize::Wide => (5, 24.0, 8.0, 16.0, 44.0, 5),
            TileSize::Large => (9, 32.0, 12.0, 16.0, 44.0, 3),
            _ => (4, 20.0, 4.0, 22.0, 12.0, 2),
        };
        for index in 0..tiles.len().min(cells) {
            let column = (index % columns) as f32;
            let row = (index / columns) as f32;
            let cell = square(
                bounds,
                origin_x + column * (icon + gap),
                origin_y + row * (icon + gap),
                icon,
            );
            let overflow = tiles.len() > cells && index == cells - 1;
            if overflow {
                let chip = Shape::RoundedRect {
                    bounds: cell,
                    radius: 4.0,
                };
                context.fill_shape(&chip, Fill::Solid(palette.plate_hover))?;
                let more = format!("+{}", tiles.len() - (cells - 1));
                context.draw_text(
                    &more,
                    TextStyle::Label,
                    cell,
                    palette.text_secondary,
                    TextAlignment::Center,
                )?;
            } else {
                self.draw_icon(context, palette, tile_glyph(&tiles[index]), cell, 1.0)?;
            }
        }
        match size {
            TileSize::Wide | TileSize::Large => context.draw_text(
                name,
                TextStyle::BodyStrong,
                line(bounds, 16.0, 12.0, bounds.width() - 32.0, 20.0),
                palette.text_primary,
                TextAlignment::Leading,
            ),
            _ => context.draw_text(
                name,
                TextStyle::Caption,
                line(bounds, 6.0, 64.0, 76.0, 16.0),
                palette.text_primary,
                TextAlignment::Center,
            ),
        }
    }

    /// The icon box: an app's initial or a glyph on a plate.
    pub(super) fn draw_icon(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        glyph: TileGlyph,
        bounds: LogicalRect,
        alpha: f32,
    ) -> Result<(), RenderError> {
        let side = bounds.width();
        let plate = match self.style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds,
                radius: (side * 0.22).round(),
            },
            BarStyle::Console => Shape::Chamfer {
                bounds,
                cut: (side * 0.16).round(),
            },
        };
        let dim = |color: Color| color.with_alpha(color.alpha * alpha);
        context.fill_shape(&plate, Fill::Solid(dim(palette.surface_control)))?;
        match glyph {
            TileGlyph::Letter(letter) => {
                let style = if side >= 32.0 {
                    TextStyle::BodyStrong
                } else {
                    TextStyle::CaptionStrong
                };
                context.draw_text(
                    &letter.to_string(),
                    style,
                    bounds,
                    dim(palette.text_secondary),
                    TextAlignment::Center,
                )
            }
            TileGlyph::Glyph(glyph) => {
                let inset = (side * 0.2).round();
                let glyph_box = LogicalRect {
                    left: bounds.left + inset,
                    top: bounds.top + inset,
                    right: bounds.right - inset,
                    bottom: bounds.bottom - inset,
                };
                context.stroke_glyph(glyph, glyph_box, dim(palette.text_secondary), self.finish())
            }
        }
    }

    /// A page with nothing on it: a hexagon outline and two lines, centred.
    pub(super) fn draw_empty_page(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        body: LogicalRect,
    ) -> Result<(), RenderError> {
        let center_x = (body.left + body.right) / 2.0;
        let top = (body.top + body.bottom) / 2.0 - 48.0;
        let hexagon = Shape::Hexagon {
            bounds: LogicalRect {
                left: center_x - 20.0,
                top,
                right: center_x + 20.0,
                bottom: top + 35.0,
            },
            point_depth: 10.0,
            axis: ShapeAxis::Horizontal,
        };
        context.outline_shape(&hexagon, palette.stroke_strong)?;
        let first = LogicalRect {
            left: body.left,
            top: top + 47.0,
            right: body.right,
            bottom: top + 67.0,
        };
        context.draw_text(
            "This page is empty",
            TextStyle::Body,
            first,
            palette.text_secondary,
            TextAlignment::Center,
        )?;
        let second = LogicalRect {
            top: first.bottom + 4.0,
            bottom: first.bottom + 20.0,
            ..first
        };
        context.draw_text(
            "Tiles you pin to this page show here",
            TextStyle::Caption,
            second,
            palette.text_tertiary,
            TextAlignment::Center,
        )
    }
}
