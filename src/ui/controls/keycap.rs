//! The keycap: a key's name in a thin rounded frame ("Esc", "Enter"), the one
//! component every key hint draws with.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};

const PADDING_X: f32 = 4.0;
const HEIGHT: f32 = 16.0;

/// A keycap's width around text `text_width` wide.
pub(in crate::ui) fn keycap_width(text_width: f32) -> f32 {
    (text_width + PADDING_X * 2.0).ceil()
}

/// Draw a keycap reading `text`, vertically centred on `center_y`, starting at
/// `left` (or ending at `left` when `from_right`). Returns its bounds.
pub(in crate::ui) fn draw_keycap(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    text: &str,
    left: f32,
    center_y: f32,
    from_right: bool,
) -> Result<LogicalRect, RenderError> {
    let width = keycap_width(context.measure_text(text, TextStyle::Label).width);
    let left = if from_right { left - width } else { left };
    let bounds = LogicalRect {
        left,
        top: center_y - HEIGHT / 2.0,
        right: left + width,
        bottom: center_y + HEIGHT / 2.0,
    };
    let frame = match style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds,
            radius: 3.0,
        },
        BarStyle::Console => Shape::Chamfer { bounds, cut: 2.0 },
    };
    context.outline_shape(&frame, palette.stroke_strong)?;
    context.draw_text(
        text,
        TextStyle::Label,
        bounds,
        palette.text_secondary,
        TextAlignment::Center,
    )?;
    Ok(bounds)
}
