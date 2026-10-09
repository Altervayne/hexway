//! The checkbox: a 16 DIP box, filled with the accent and a check when on.
//! Console squares it.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape};
use crate::ui::glyphs::glyph_edit;

pub(in crate::ui) const CHECKBOX_SIDE: f32 = 16.0;

/// Draw a checkbox at `bounds` (16 x 16).
pub(in crate::ui) fn draw_checkbox(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    on: bool,
    disabled: bool,
) -> Result<(), RenderError> {
    let shape = match style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds,
            radius: 3.0,
        },
        BarStyle::Console => Shape::Rect(bounds),
    };
    if on {
        let fill = if disabled {
            palette.text_disabled
        } else {
            palette.accent
        };
        context.fill_shape(&shape, Fill::Solid(fill))?;
        let check = LogicalRect {
            left: bounds.left + 2.0,
            top: bounds.top + 2.0,
            right: bounds.right - 2.0,
            bottom: bounds.bottom - 2.0,
        };
        let ink = if disabled {
            palette.surface_raised
        } else {
            palette.on_accent
        };
        context.stroke_glyph(
            &glyph_edit::CHECK,
            check,
            ink,
            crate::render::GlyphFinish::Round,
        )?;
    } else {
        let outline = if disabled {
            palette.stroke_subtle
        } else {
            palette.stroke_strong
        };
        context.outline_shape(&shape, outline)?;
    }
    Ok(())
}
