//! The three formats of the colour shown, HEX, RGB and HSL, one row each in
//! a card: the name, the value as code (the same in every language), the tick
//! on the copy format and the copy glyph. A click anywhere on a row copies
//! that format. Before any pick the values read "-" and nothing answers.

// -- Crate Imports --
use super::history_window::{Drawn, FORMATS_TOP, HistoryTarget, SIDE, Scene, colour_in_format};
use crate::config::CopyFormat;
use crate::render::{Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::glyphs::{glyph_edit, glyph_tools};
use crate::ui::settings_copy as copy;

/// A format row's height, and the card's width.
pub const FORMAT_ROW: f32 = 36.0;
const CARD_RIGHT: f32 = 304.0;

/// The formats in the card's order, with the words that name each.
pub const FORMATS: [(CopyFormat, crate::locale::TextKey); 3] = [
    (CopyFormat::Hex, copy::HISTORY_FORMAT_HEX),
    (CopyFormat::Rgb, copy::HISTORY_FORMAT_RGB),
    (CopyFormat::Hsl, copy::HISTORY_FORMAT_HSL),
];

/// Draw the card, recording a hit for each row while a colour is shown.
pub(super) fn draw_formats(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    drawn: &mut Drawn,
) -> Result<(), RenderError> {
    let palette = scene.palette;
    let card = LogicalRect { left: SIDE, top: FORMATS_TOP, right: CARD_RIGHT, bottom: FORMATS_TOP + FORMAT_ROW * 3.0 };
    context.fill_shape(&scene.shape(card), Fill::Solid(palette.surface_raised))?;
    context.outline_shape(&scene.shape(card), palette.stroke_subtle)?;
    let current = scene.state.current;
    let chosen = scene.facts.settings.picker.copy_format;
    for (index, (format, name)) in FORMATS.into_iter().enumerate() {
        let row = LogicalRect {
            top: card.top + FORMAT_ROW * index as f32,
            bottom: card.top + FORMAT_ROW * (index as f32 + 1.0),
            ..card
        };
        let target = HistoryTarget::Format(index);
        let (hovered, pressed) = scene.is_hot(target);
        if index > 0 {
            let line = LogicalRect { left: row.left + 12.0, right: row.right - 12.0, bottom: row.top + 1.0, ..row };
            context.fill_rect(line, palette.stroke_subtle)?;
        }
        if let Some((_, level)) = scene.flash.filter(|(flashed, _)| *flashed == index) {
            let plate = LogicalRect { left: row.left + 4.0, top: row.top + 4.0, right: row.right - 4.0, bottom: row.bottom - 4.0 };
            let wash = Color { alpha: palette.accent_wash_strong.alpha * level, ..palette.accent_wash_strong };
            context.fill_shape(&Shape::RoundedRect { bounds: plate, radius: if scene.radius() > 0.0 { 6.0 } else { 0.0 } }, Fill::Solid(wash))?;
        }
        if current.is_some() && (hovered || pressed) {
            let plate = LogicalRect { left: row.left + 4.0, top: row.top + 4.0, right: row.right - 4.0, bottom: row.bottom - 4.0 };
            let fill = if pressed { palette.surface_pressed } else { palette.surface_control };
            context.fill_shape(&Shape::RoundedRect { bounds: plate, radius: if scene.radius() > 0.0 { 6.0 } else { 0.0 } }, Fill::Solid(fill))?;
        }
        let label = LogicalRect { left: row.left + 12.0, right: row.left + 66.0, ..row };
        context.draw_text(scene.catalog.text(name), TextStyle::Label, label, palette.text_tertiary, TextAlignment::Leading)?;
        let value = LogicalRect { left: row.left + 72.0, right: row.right - 52.0, ..row };
        match current {
            Some(colour) => {
                let text = colour_in_format(format, colour);
                context.draw_text(&text, TextStyle::Body, value, palette.text_primary, TextAlignment::Leading)?;
            }
            None => {
                context.draw_text(scene.catalog.text(copy::HISTORY_NONE), TextStyle::Body, value, palette.text_tertiary, TextAlignment::Leading)?;
            }
        }
        let ink = match (current.is_some(), hovered) {
            (false, _) => palette.text_disabled,
            (true, true) => palette.text_primary,
            (true, false) => palette.text_tertiary,
        };
        if current.is_some() && format == chosen {
            let tick = LogicalRect { left: row.right - 48.0, top: row.top + 12.0, right: row.right - 36.0, bottom: row.top + 24.0 };
            context.stroke_glyph(&glyph_edit::CHECK, tick, palette.text_tertiary, scene.finish())?;
        }
        let copy_box = LogicalRect { left: row.right - 32.0, top: row.top + 10.0, right: row.right - 16.0, bottom: row.top + 26.0 };
        context.stroke_glyph(&glyph_tools::DUPLICATE, copy_box, ink, scene.finish())?;
        if scene.focus_visible && scene.focus == Some(target) {
            crate::ui::controls::draw_focus_ring(context, palette, scene.style, row, scene.radius())?;
        }
        if current.is_some() {
            drawn.hits.push((row, target));
        }
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::FORMATS;
    use crate::config::CopyFormat;
    use crate::locale::Catalog;

    #[test]
    fn the_card_lists_hex_rgb_and_hsl_in_that_order_named_the_same_in_every_language() {
        let formats: Vec<CopyFormat> = FORMATS.iter().map(|(format, _)| *format).collect();
        assert_eq!(formats, [CopyFormat::Hex, CopyFormat::Rgb, CopyFormat::Hsl]);
        for tag in ["en", "fr"] {
            let catalog = Catalog::bundled(tag).unwrap_or_else(Catalog::english);
            let names: Vec<&str> = FORMATS.iter().map(|(_, name)| catalog.text(*name)).collect();
            assert_eq!(names, ["HEX", "RGB", "HSL"], "{tag}");
        }
    }
}
