//! The mark on a plate that stands for one of Hexway's own windows: in the
//! window list, and as that window's icon in Alt+Tab and Explorer's taskbar when
//! the program carries no icon of its own.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape};
use crate::ui::glyphs::glyph_settings;

/// The mark on a plate filling `bounds`, at `opacity`.
pub(in crate::ui) fn draw_own_mark(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    opacity: f32,
    palette: &Palette,
) -> Result<(), RenderError> {
    let plate = Shape::RoundedRect {
        bounds,
        radius: (bounds.width() * 0.2).round(),
    };
    let plate_color = palette
        .plate_hover
        .with_alpha(palette.plate_hover.alpha * opacity);
    context.fill_shape(&plate, Fill::Solid(plate_color))?;
    let inset = (bounds.width() * 0.1).round();
    let mark = LogicalRect {
        left: bounds.left + inset,
        top: bounds.top + inset,
        right: bounds.right - inset,
        bottom: bounds.bottom - inset,
    };
    context.stroke_glyph(
        &glyph_settings::HEXWAY,
        mark,
        palette.accent,
        GlyphFinish::Round,
    )
}

/// The own window icon when the program carries none, filling the whole
/// drawing. Its plate is opaque, so the icon reads on a light taskbar as well
/// as a dark one.
pub fn paint_own_icon(
    context: &mut RenderContext<'_>,
    palette: &Palette,
) -> Result<(), RenderError> {
    let size = context.bar_size();
    let bounds = LogicalRect {
        left: 0.0,
        top: 0.0,
        right: size.width,
        bottom: size.height,
    };
    let plate = Shape::RoundedRect {
        bounds,
        radius: (bounds.width() * 0.2).round(),
    };
    context.fill_shape(&plate, Fill::Solid(palette.surface_base))?;
    draw_own_mark(context, bounds, 1.0, palette)
}
