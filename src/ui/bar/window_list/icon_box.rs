//! A window button's icon box: the app's icon one pixel to one pixel, its
//! plate alone while the icon is on its way (the bar's spinner turns above
//! it), its initial on the plate when none will come, or, for one of
//! Hexway's own windows, its own icon when it has one and it is read, else
//! the logo, on no plate.

// -- Crate Imports --
use super::WindowSlot;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::glyphs::{draw_own_logo, waits_for};
use crate::ui::start::{TileGlyph, icon_key};

/// The icon one pixel to one pixel, its plate while it is on its way, or the
/// app's initial on the plate.
pub(super) fn draw_icon_box(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    bounds: LogicalRect,
    opacity: f32,
    palette: &Palette,
) -> Result<(), RenderError> {
    let mut waiting = false;
    if let Some(of) = &slot.icon {
        let pixels = context
            .dpi_scale()
            .logical_to_physical(bounds.width())
            .max(1) as u32;
        let key = icon_key(of, pixels);
        if context.draw_image(key, bounds, opacity)? {
            return Ok(());
        }
        if !slot.own {
            waiting = waits_for(context, key, bounds);
        }
    }
    if slot.own {
        return draw_own_logo(context, bounds, &palette.logo, opacity);
    }
    let dim = |color: Color| color.with_alpha(color.alpha * opacity);
    let plate = Shape::RoundedRect {
        bounds,
        radius: (bounds.width() * 0.22).round(),
    };
    context.fill_shape(&plate, Fill::Solid(dim(palette.surface_control)))?;
    if waiting {
        return Ok(());
    }
    let text = match slot.face.map(|face| face.0) {
        Some(TileGlyph::Glyph(glyph)) => {
            let inset = (bounds.width() * 0.2).round();
            let glyph_box = LogicalRect {
                left: bounds.left + inset,
                top: bounds.top + inset,
                right: bounds.right - inset,
                bottom: bounds.bottom - inset,
            };
            let ink = dim(palette.text_secondary);
            return context.stroke_glyph(glyph, glyph_box, ink, GlyphFinish::Round);
        }
        Some(TileGlyph::Pair(first, second)) => format!("{first}{second}"),
        Some(TileGlyph::Letter(letter)) => letter.to_string(),
        None => slot.initial.to_string(),
    };
    context.draw_text(
        &text,
        TextStyle::CaptionStrong,
        bounds,
        dim(palette.text_secondary),
        TextAlignment::Center,
    )
}
