//! A window button's icon box: the app's icon one pixel to one pixel, its
//! plate alone while the icon is on its way (the bar's spinner turns above
//! it), its initial on the plate when none will come, or the mark on a plate
//! for one of Hexway's own windows.

// -- Crate Imports --
use super::WindowSlot;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::glyphs::{draw_own_mark, waits_for};
use crate::ui::start::icon_key;

/// The icon one pixel to one pixel, its plate while it is on its way, or the
/// app's initial on the plate.
pub(super) fn draw_icon_box(
    context: &mut RenderContext<'_>,
    slot: &WindowSlot,
    bounds: LogicalRect,
    opacity: f32,
    palette: &Palette,
) -> Result<(), RenderError> {
    if slot.own {
        return draw_own_mark(context, bounds, opacity, palette);
    }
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
        waiting = waits_for(context, key, bounds);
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
    context.draw_text(
        &slot.initial.to_string(),
        TextStyle::CaptionStrong,
        bounds,
        dim(palette.text_secondary),
        TextAlignment::Center,
    )
}
