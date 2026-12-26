//! The parts a recording draws on the instrument bar and its own control
//! bar: the record dot (a circle, a hexagon in the console style), the
//! accent Record button that carries it, and a toggle that names its state
//! in words, its glyph slashed while off.

// -- Crate Imports --
use super::bar_parts::finish;
use super::instrument_bar::{GLYPH_GAP, OPTION_GLYPH, OPTION_PADDING};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, Glyph, LogicalPoint, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::controls::{PressLook, centred_box, control_plate};

/// The record dot's side.
pub(in crate::ui) const RECORD_DOT: f32 = 10.0;

/// A dot of `side` centred in `bounds`, in `colour`: round, or a hexagon in
/// the console style.
pub(in crate::ui) fn draw_dot(
    context: &mut RenderContext<'_>,
    style: BarStyle,
    (bounds, side): (LogicalRect, f32),
    colour: Color,
) -> Result<(), RenderError> {
    let dot = centred_box(bounds, side);
    let shape = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds: dot, radius: side / 2.0 },
        BarStyle::Console => Shape::Hexagon { bounds: dot, point_depth: side / 4.0, axis: ShapeAxis::Horizontal },
    };
    context.fill_shape(&shape, Fill::Solid(colour))
}

/// A line through a glyph's box from its top-left to its bottom-right: off.
pub(in crate::ui) fn draw_slash(context: &mut RenderContext<'_>, glyph: LogicalRect, colour: Color) -> Result<(), RenderError> {
    let from = LogicalPoint { x: glyph.left + 2.0, y: glyph.top + 2.0 };
    let to = LogicalPoint { x: glyph.right - 2.0, y: glyph.bottom - 2.0 };
    context.draw_line(from, to, 1.5, colour)
}

/// The Record button: the accent plate, lighter on a hover and darker on a
/// press, the dot (or the glyph, where one is given) and the words in the
/// ink on it; dim while it cannot.
pub(in crate::ui) fn draw_record_button(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    bounds: LogicalRect,
    (label, glyph): (&str, Option<&Glyph>),
    look: PressLook,
) -> Result<(), RenderError> {
    let (plate, ink) = match (look.disabled, look.pressed, look.hovered) {
        (true, ..) => (palette.surface_control, palette.text_disabled),
        (false, true, _) => (palette.accent_pressed, palette.on_accent),
        (false, false, true) => (palette.accent_hover, palette.on_accent),
        (false, false, false) => (palette.accent, palette.on_accent),
    };
    context.fill_shape(&control_plate(style, bounds, 6.0), Fill::Solid(plate))?;
    let left = bounds.left + OPTION_PADDING.0;
    let mark = if glyph.is_some() { OPTION_GLYPH } else { RECORD_DOT };
    let mark_box = LogicalRect { left, right: left + mark, ..bounds };
    match glyph {
        Some(glyph) => context.stroke_glyph(glyph, centred_box(mark_box, OPTION_GLYPH), ink, finish(style))?,
        None => draw_dot(context, style, (mark_box, RECORD_DOT), ink)?,
    }
    let words = LogicalRect { left: mark_box.right + GLYPH_GAP, right: bounds.right - OPTION_PADDING.0 + 1.0, ..bounds };
    context.draw_text(label, TextStyle::BodyStrong, words, ink, TextAlignment::Leading)
}

/// A toggle that names its state: the accent wash while on, the control
/// plate on a hover; its glyph slashed while off; its words, then the word
/// for its state; all dim while it cannot turn.
pub(in crate::ui) fn draw_switch(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    bounds: LogicalRect,
    (glyph, label, state, on): (&Glyph, &str, &str, bool),
    look: PressLook,
) -> Result<(), RenderError> {
    let plate = match (look.disabled, on, look.hovered || look.pressed) {
        (true, ..) => None,
        (false, true, _) => Some(palette.accent_wash),
        (false, false, true) => Some(palette.surface_control),
        (false, false, false) => None,
    };
    if let Some(plate) = plate {
        context.fill_shape(&control_plate(style, bounds, 6.0), Fill::Solid(plate))?;
    }
    let (ink, quiet) = match (look.disabled, on) {
        (true, _) => (palette.text_disabled, palette.text_disabled),
        (false, true) => (palette.written.accent, palette.written.accent),
        (false, false) => (palette.text_secondary, palette.text_tertiary),
    };
    let left = bounds.left + OPTION_PADDING.1;
    let glyph_box = centred_box(LogicalRect { left, right: left + OPTION_GLYPH, ..bounds }, OPTION_GLYPH);
    context.stroke_glyph(glyph, glyph_box, ink, finish(style))?;
    if !on {
        draw_slash(context, glyph_box, quiet)?;
    }
    let label_width = context.measure_text(label, TextStyle::Caption).width.ceil();
    let words = LogicalRect { left: glyph_box.right + GLYPH_GAP, right: glyph_box.right + GLYPH_GAP + label_width + 1.0, ..bounds };
    context.draw_text(label, TextStyle::Caption, words, ink, TextAlignment::Leading)?;
    let pip = LogicalRect { left: words.right - 1.0 + GLYPH_GAP, right: bounds.right - OPTION_PADDING.1 + 1.0, ..bounds };
    context.draw_text(state, TextStyle::Caption, pip, quiet, TextAlignment::Leading)
}
