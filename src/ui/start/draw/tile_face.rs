//! A tile's own look, drawn: its icon box (its own picture, contained or
//! under a mask; a glyph or letters on a plate; else the automatic icon), a
//! picture filling the whole tile with its name on a flat band and a feather
//! above it, and a quick command's glyph by its kind. A picture the device
//! does not hold yet, or whose file is gone, leaves the automatic look.

// -- Crate Imports --
use super::tile::line;
use crate::config::{BarStyle, IconShape, StartTile, TileIcon, TileSize};
use crate::render::theme::{Palette, TILE_SCRIM_ALPHA, label_colour_on, object_colour};
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::glyphs::draw_listed_glyph;
use crate::ui::glyphs::glyph_tokens::glyph_for_token;
use crate::ui::start::Start;
use crate::ui::start::icons::tile_icon;
use crate::ui::start::tile_face::{
    WIDE_COLUMN, fill_box, filled_picture, icon_fit, icon_picture, picture_request,
};
use crate::ui::start::tiles::{TileGlyph, tile_glyph};

impl Start {
    /// Draw `tile`'s icon box at `bounds`.
    pub(super) fn draw_face(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        tile: &StartTile,
        bounds: LogicalRect,
        alpha: f32,
    ) -> Result<(), RenderError> {
        let side = bounds.width();
        let scale = context.dpi_scale();
        if let Some((name, shape)) = icon_picture(tile) {
            let key = picture_request(name, icon_fit(shape), (side, side), scale).key;
            let drawn = match shape {
                IconShape::AsIs => context.draw_image(key, bounds, alpha)?,
                _ => context.fill_shape_with_image(&mask(shape, bounds), key, alpha)?,
            };
            if drawn {
                return Ok(());
            }
        }
        let plate_colour = tile.appearance.plate.as_deref().and_then(object_colour);
        match &tile.appearance.icon {
            Some(TileIcon::Glyph(token)) => {
                if let Some(glyph) = glyph_for_token(token) {
                    return self.draw_plated(
                        context,
                        palette,
                        TileGlyph::Glyph(glyph),
                        plate_colour,
                        bounds,
                    );
                }
            }
            Some(TileIcon::Letters(letters)) => {
                return self.draw_letters(context, palette, letters, plate_colour, bounds);
            }
            _ => {}
        }
        let glyph = match &tile.target {
            Some(target) => self.runs.commands.find(target).map_or_else(
                || tile_glyph(tile),
                |command| TileGlyph::Glyph(self.runs.commands.glyph(command)),
            ),
            None => tile_glyph(tile),
        };
        let icon = tile_icon(tile, &self.apps);
        self.draw_icon(context, palette, glyph, bounds, alpha, icon.as_ref())
    }

    /// A glyph on its plate: an object colour, or the plain control plate.
    fn draw_plated(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        glyph: TileGlyph,
        plate: Option<Color>,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some(plate) = plate else {
            return self.draw_icon(context, palette, glyph, bounds, 1.0, None);
        };
        let side = bounds.width();
        context.fill_shape(&self.icon_plate(bounds), Fill::Solid(plate))?;
        let ink = label_colour_on(plate, palette).unwrap_or(palette.text_primary);
        if let TileGlyph::Glyph(glyph) = glyph {
            let inset = (side * 0.2).round();
            let glyph_box = LogicalRect {
                left: bounds.left + inset,
                top: bounds.top + inset,
                right: bounds.right - inset,
                bottom: bounds.bottom - inset,
            };
            draw_listed_glyph(context, glyph, glyph_box, ink, self.finish())?;
        }
        Ok(())
    }

    fn draw_letters(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        letters: &str,
        plate: Option<Color>,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let plate = plate.unwrap_or(palette.surface_control);
        context.fill_shape(&self.icon_plate(bounds), Fill::Solid(plate))?;
        let ink = label_colour_on(plate, palette).unwrap_or(palette.text_primary);
        let style = if bounds.width() >= 32.0 {
            TextStyle::BodyStrong
        } else {
            TextStyle::CaptionStrong
        };
        context.draw_text(letters, style, bounds, ink, TextAlignment::Center)
    }

    /// An icon box's plate: round on premium, chamfered on console, both in
    /// step with its side.
    pub(super) fn icon_plate(&self, bounds: LogicalRect) -> Shape {
        let side = bounds.width();
        match self.style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds,
                radius: (side * 0.22).round(),
            },
            BarStyle::Console => Shape::Chamfer {
                bounds,
                cut: (side * 0.16).round(),
            },
        }
    }

    /// Draw `tile` filled by its own picture, when it is filled and the device
    /// holds the picture. Returns whether it drew.
    pub(super) fn draw_filled_tile(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        tile: &StartTile,
        bounds: LogicalRect,
        name_color: Color,
    ) -> Result<bool, RenderError> {
        let Some((name, fit)) = filled_picture(tile) else {
            return Ok(false);
        };
        let key = picture_request(name, fit, fill_box(tile.size), context.dpi_scale()).key;
        let shape = self.tile_shape(bounds, tile.size);
        let label = tile.label.as_str();
        if tile.size == TileSize::Wide {
            let column = LogicalRect {
                right: bounds.left + WIDE_COLUMN,
                ..bounds
            };
            let mut drawn = false;
            context.with_clip(column, |context| {
                drawn = context.fill_shape_with_image(&shape, key, 1.0)?;
                Ok(())
            })?;
            if drawn {
                context.draw_text(
                    label,
                    TextStyle::BodyStrong,
                    line(bounds, 84.0, 16.0, 88.0, 20.0),
                    name_color,
                    TextAlignment::Leading,
                )?;
            }
            return Ok(drawn);
        }
        if !context.fill_shape_with_image(&shape, key, 1.0)? {
            return Ok(false);
        }
        let (band, style) = match tile.size {
            TileSize::Small => return Ok(true),
            TileSize::Medium => (28.0, TextStyle::Caption),
            _ => (40.0, TextStyle::BodyStrong),
        };
        let band_rect = LogicalRect {
            top: bounds.bottom - band,
            ..bounds
        };
        let feather = LogicalRect {
            top: band_rect.top - 12.0,
            bottom: band_rect.top,
            ..bounds
        };
        let clear = palette.surface_base.with_alpha(0.0);
        let scrim = palette.surface_base.with_alpha(TILE_SCRIM_ALPHA);
        context.fill_shape(
            &Shape::Rect(feather),
            Fill::VerticalGradient {
                top: clear,
                bottom: scrim,
            },
        )?;
        context.with_clip(band_rect, |context| {
            context.fill_shape(&shape, Fill::Solid(scrim))
        })?;
        let (inset, alignment) = match tile.size {
            TileSize::Medium => (6.0, TextAlignment::Center),
            _ => (16.0, TextAlignment::Leading),
        };
        context.draw_text(
            label,
            style,
            LogicalRect {
                left: band_rect.left + inset,
                right: band_rect.right - inset,
                ..band_rect
            },
            palette.text_primary,
            alignment,
        )?;
        Ok(true)
    }

    /// A small mark's underlay over a picture, so it reads on any image.
    pub(super) fn draw_mark_halo(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        tile: &StartTile,
        mark: LogicalRect,
    ) -> Result<(), RenderError> {
        if filled_picture(tile).is_none() {
            return Ok(());
        }
        let halo = LogicalRect {
            left: mark.left - 2.0,
            top: mark.top - 2.0,
            right: mark.right + 2.0,
            bottom: mark.bottom + 2.0,
        };
        context.fill_shape(
            &Shape::RoundedRect {
                bounds: halo,
                radius: 3.0,
            },
            Fill::Solid(palette.surface_base.with_alpha(0.72)),
        )
    }
}

/// The mask a picture in an icon box takes.
fn mask(shape: IconShape, bounds: LogicalRect) -> Shape {
    let side = bounds.width();
    match shape {
        IconShape::AsIs => Shape::Rect(bounds),
        IconShape::RoundedSquare => Shape::RoundedRect {
            bounds,
            radius: (side * 0.21).round(),
        },
        IconShape::Circle => Shape::RoundedRect {
            bounds,
            radius: side / 2.0,
        },
        IconShape::Hexagon => Shape::Hexagon {
            bounds,
            point_depth: (side * 0.25).round(),
            axis: ShapeAxis::Horizontal,
        },
    }
}
