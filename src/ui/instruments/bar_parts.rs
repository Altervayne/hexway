//! Drawing the instrument bar's richer parts: a segmented choice, with its
//! chosen option on the pressed plate, each option's glyph and label and an
//! option that cannot be taken dim; a chip of a swatch and its value; a
//! toggle, lit or plain and ringed while it shows what a held key changes;
//! and a button that opens a menu under it. Where they go is `instrument_bar`'s.

// -- Crate Imports --
use super::instrument_bar::{
    CHEVRON, CHIP_GAP, CHIP_SWATCH, GLYPH_GAP, OPTION_GLYPH, OPTION_PADDING, TEXT_PADDING, option_style,
};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, Glyph, GlyphFinish, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::{PressLook, centred_box, control_plate, draw_corner_ticks, draw_press_plate};
use crate::ui::glyphs::glyph_tools::CHEVRON_DOWN;

/// A menu button: transparent at rest, the control plate on a hover, and
/// framed while its menu is open; its glyph, its words and a chevron.
pub(super) fn draw_menu_button(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    bounds: LogicalRect,
    (glyph, label, open): (&Glyph, &str, bool),
    look: PressLook,
) -> Result<(), RenderError> {
    let plate = control_plate(style, bounds, 6.0);
    if open || look.hovered || look.pressed {
        let fill = if look.pressed { palette.surface_pressed } else { palette.surface_control };
        context.fill_shape(&plate, Fill::Solid(fill))?;
    }
    if open {
        context.outline_shape(&plate, palette.stroke_strong)?;
    }
    let ink = if open || look.hovered { palette.text_primary } else { palette.text_secondary };
    let left = bounds.left + OPTION_PADDING.1;
    let glyph_box = LogicalRect { left, right: left + OPTION_GLYPH, ..bounds };
    context.stroke_glyph(glyph, centred_box(glyph_box, OPTION_GLYPH), ink, finish(style))?;
    let chevron_right = bounds.right - OPTION_PADDING.1;
    let words = LogicalRect { left: glyph_box.right + GLYPH_GAP, right: chevron_right - CHEVRON - GLYPH_GAP + 1.0, ..bounds };
    context.draw_text(label, TextStyle::Body, words, ink, TextAlignment::Leading)?;
    let chevron = LogicalRect { left: chevron_right - CHEVRON, right: chevron_right, ..bounds };
    context.stroke_glyph(&CHEVRON_DOWN, centred_box(chevron, CHEVRON), ink, finish(style))
}

/// A chip: a control plate holding the swatch and the value.
pub(super) fn draw_chip(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    bounds: LogicalRect,
    ((red, green, blue), text): ((u8, u8, u8), &str),
) -> Result<(), RenderError> {
    let plate = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius: 6.0 },
        BarStyle::Console => Shape::Rect(bounds),
    };
    context.fill_shape(&plate, Fill::Solid(palette.surface_control))?;
    context.outline_shape(&plate, palette.stroke_subtle)?;
    let (left, middle) = (bounds.left + TEXT_PADDING, (bounds.top + bounds.bottom) / 2.0);
    let swatch = LogicalRect { left, top: middle - CHIP_SWATCH / 2.0, right: left + CHIP_SWATCH, bottom: middle + CHIP_SWATCH / 2.0 };
    let shape = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds: swatch, radius: 3.0 },
        BarStyle::Console => Shape::Rect(swatch),
    };
    context.fill_shape(&shape, Fill::Solid(Color::from_rgb8(red, green, blue)))?;
    context.outline_shape(&shape, palette.stroke_strong)?;
    let words = LogicalRect { left: swatch.right + CHIP_GAP, right: bounds.right - TEXT_PADDING, ..bounds };
    context.draw_text(text, TextStyle::Caption, words, palette.text_primary, TextAlignment::Leading)
}

/// A toggle: lit in the accent wash, stronger under the pointer, or the plain
/// press plate; `ring` frames it in the accent, and an unlit ringed glyph
/// reads in the primary ink.
pub(super) fn draw_toggle(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    bounds: LogicalRect,
    (glyph, on, ring): (&Glyph, bool, bool),
    look: PressLook,
) -> Result<(), RenderError> {
    let plate = control_plate(style, bounds, 6.0);
    if on {
        let wash = if look.hovered { palette.accent_wash_strong } else { palette.accent_wash };
        context.fill_shape(&plate, Fill::Solid(wash))?;
    } else {
        draw_press_plate(context, palette, style, bounds, look)?;
    }
    if ring {
        context.outline_shape(&plate, palette.accent)?;
    }
    let ink = match (on, ring) {
        (true, _) => palette.written.accent,
        (false, true) => palette.text_primary,
        (false, false) => palette.text_secondary,
    };
    context.stroke_glyph(glyph, centred_box(bounds, OPTION_GLYPH), ink, finish(style))
}

pub(super) fn finish(style: BarStyle) -> GlyphFinish {
    match style {
        BarStyle::Premium => GlyphFinish::Round,
        BarStyle::Console => GlyphFinish::Square,
    }
}

/// A choice's track, its chosen option on the pressed plate, each option's
/// glyph and label.
pub(super) fn draw_choice(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    (track, boxes): (LogicalRect, &[LogicalRect]),
    (options, chosen, small): (&[(Option<&'static Glyph>, &str)], usize, bool),
    look: impl Fn(usize) -> PressLook,
) -> Result<(), RenderError> {
    let shape = |bounds: LogicalRect, radius: f32| match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius },
        BarStyle::Console => Shape::Rect(bounds),
    };
    context.fill_shape(&shape(track, 6.0), Fill::Solid(palette.surface_control))?;
    context.outline_shape(&shape(track, 6.0), palette.stroke_subtle)?;
    let padding = if small { OPTION_PADDING.1 } else { OPTION_PADDING.0 };
    for (index, ((glyph, label), option)) in options.iter().zip(boxes).enumerate() {
        let state = look(index);
        let plate = match (index == chosen, state.hovered || state.pressed) {
            (true, _) => Some(palette.surface_pressed),
            (false, true) if !state.disabled => Some(palette.plate_hover),
            (false, _) => None,
        };
        if let Some(plate) = plate {
            context.fill_shape(&shape(*option, 4.0), Fill::Solid(plate))?;
        }
        if index == chosen && style == BarStyle::Console {
            draw_corner_ticks(context, palette, *option)?;
        }
        let ink = match (state.disabled, index == chosen || state.hovered) {
            (true, _) => palette.text_disabled,
            (false, true) => palette.text_primary,
            (false, false) => palette.text_secondary,
        };
        let mut text = LogicalRect { left: option.left + padding, right: option.right - padding, ..*option };
        if let Some(glyph) = glyph {
            let (middle, half) = ((option.top + option.bottom) / 2.0, OPTION_GLYPH / 2.0);
            let glyph_box =
                LogicalRect { left: text.left, top: middle - half, right: text.left + OPTION_GLYPH, bottom: middle + half };
            context.stroke_glyph(glyph, glyph_box, ink, finish(style))?;
            text.left += OPTION_GLYPH + GLYPH_GAP;
        }
        context.draw_text(label, option_style(small), text, ink, TextAlignment::Leading)?;
    }
    Ok(())
}
