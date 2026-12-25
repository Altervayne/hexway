//! The icon button and the link row the status panels share. An icon button
//! is a glyph on a plate that shows on hover and press; disabled, its glyph
//! dims and it shows no plate. A link row opens one of Windows' own pages:
//! never a toggle's look, no fill and no state colour, its second line saying
//! where it leads and an external glyph at its end.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, Glyph, GlyphFinish, LogicalRect, RenderContext, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::glyphs::glyph_edit::EXTERNAL;

/// How a button or a row draws now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct PressLook {
    pub(in crate::ui) hovered: bool,
    pub(in crate::ui) pressed: bool,
    pub(in crate::ui) disabled: bool,
}

impl PressLook {
    /// Whether it draws a plate.
    pub(in crate::ui) fn lit(self) -> bool {
        !self.disabled && (self.hovered || self.pressed)
    }
}

/// A plate's shape: rounded, or chamfered on console.
pub(in crate::ui) fn control_plate(style: BarStyle, bounds: LogicalRect, radius: f32) -> Shape {
    match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius },
        BarStyle::Console => Shape::Chamfer { bounds, cut: 2.0 },
    }
}

/// The hover or press plate under `bounds`.
pub(in crate::ui) fn draw_press_plate(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    look: PressLook,
) -> Result<(), RenderError> {
    let colour = match (look.disabled, look.pressed, look.hovered) {
        (true, _, _) => return Ok(()),
        (false, true, _) => palette.surface_pressed,
        (false, false, true) => palette.surface_control,
        (false, false, false) => return Ok(()),
    };
    context.fill_shape(&control_plate(style, bounds, 6.0), Fill::Solid(colour))
}

/// The box a glyph of `side` takes, centred in `bounds`.
pub(in crate::ui) fn centred_box(bounds: LogicalRect, side: f32) -> LogicalRect {
    let (x, y) = ((bounds.left + bounds.right) / 2.0, (bounds.top + bounds.bottom) / 2.0);
    LogicalRect {
        left: x - side / 2.0,
        top: y - side / 2.0,
        right: x + side / 2.0,
        bottom: y + side / 2.0,
    }
}

/// An icon button: its plate, then its glyph stroked at its side in its
/// colour, or dimmed when disabled.
pub(in crate::ui) fn draw_icon_button(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    (glyph, side, colour): (&Glyph, f32, Color),
    look: PressLook,
) -> Result<(), RenderError> {
    draw_press_plate(context, palette, style, bounds, look)?;
    let finish = match style {
        BarStyle::Premium => GlyphFinish::Round,
        BarStyle::Console => GlyphFinish::Square,
    };
    let ink = if look.disabled { palette.text_disabled } else { colour };
    context.stroke_glyph(glyph, centred_box(bounds, side), ink, finish)
}

/// A two-line link row in `row`: `label` over `note`, the external glyph at
/// its end; the glyph before the words is the caller's.
pub(in crate::ui) fn draw_link_row(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    row: LogicalRect,
    (label, note): (&str, &str),
    look: PressLook,
) -> Result<(), RenderError> {
    draw_press_plate(context, palette, style, row, look)?;
    let words = |top: f32, height: f32| LogicalRect {
        left: row.left + 36.0,
        top: row.top + top,
        right: row.right - 30.0,
        bottom: row.top + top + height,
    };
    context.draw_text(label, TextStyle::Body, words(6.0, 20.0), palette.text_primary, TextAlignment::Leading)?;
    context.draw_text(note, TextStyle::Caption, words(26.0, 16.0), palette.text_tertiary, TextAlignment::Leading)?;
    let external = LogicalRect {
        left: row.right - 22.0,
        right: row.right - 8.0,
        ..centred_box(row, 14.0)
    };
    let finish = match style {
        BarStyle::Premium => GlyphFinish::Round,
        BarStyle::Console => GlyphFinish::Square,
    };
    context.stroke_glyph(&EXTERNAL, external, palette.text_tertiary, finish)
}
