//! The Colour page: the colour as a hexagon and as a plate beside it, over a
//! checkerboard where it is not opaque, then the card of its six rows (HEX,
//! RGB, RGBA, HSL, HSV, CMYK). At the window's full height a line under the
//! card says what CMYK is without a printer profile; a shorter window leaves
//! it out and the CMYK row carries it as its tip.

// -- Crate Imports --
use super::code_card::{CodeRow, draw_card};
use super::colour_model::ColourRow;
use super::page::FULL_HEIGHT;
use super::tool_layout::{CHECKER_SIDE, COLOUR_CARD_TOP, SWATCH_POINT_DEPTH, card_rect, note_rect, plate_rect, swatch_rect};
use super::window::{Drawn, Scene};
use crate::locale::TextKey;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle,
};
use crate::render::theme::{Colour, Palette};
use crate::ui::start::{CHECKER_DARK, CHECKER_LIGHT};

/// What CMYK is without a printer profile; Start's colour answers say it too.
pub(super) const CMYK_NOTE: TextKey = TextKey::new("answer.cmyk_note");
/// The word before the note under the card: code, the same in every language.
const CMYK_NAME: &str = "CMYK";

/// Draw the Colour page.
pub(super) fn draw_colour_page(context: &mut RenderContext<'_>, scene: &Scene<'_>, drawn: &mut Drawn) -> Result<(), RenderError> {
    let model = scene.state.tools.colour();
    draw_swatch(context, scene.palette, (swatch_rect(scene.size), plate_rect(scene.size)), model.colour())?;
    let rows: Vec<CodeRow<'_>> = ColourRow::ALL
        .into_iter()
        .enumerate()
        .map(|(at, row)| CodeRow { name: row.label(), edit: model.row(at), refused: model.is_refused(at), copyable: model.code(at).is_some() })
        .collect();
    let card = card_rect(COLOUR_CARD_TOP, rows.len(), scene.size);
    draw_card(context, scene, card, &rows, drawn)?;
    if scene.size.height >= FULL_HEIGHT {
        let note = format!("{CMYK_NAME}: {}", scene.catalog.text(CMYK_NOTE));
        context.draw_text(&note, TextStyle::Caption, note_rect(card), scene.palette.text_tertiary, TextAlignment::Leading)?;
    }
    Ok(())
}

/// The hexagon and the plate in `colour`, each over a checkerboard when the
/// colour is not opaque, outlined.
fn draw_swatch(context: &mut RenderContext<'_>, palette: &Palette, (swatch, plate): (LogicalRect, LogicalRect), colour: Colour) -> Result<(), RenderError> {
    let hexagon = Shape::Hexagon { bounds: swatch, point_depth: SWATCH_POINT_DEPTH, axis: ShapeAxis::Horizontal };
    let (plate_bounds, plate) = (plate, Shape::RoundedRect { bounds: plate, radius: 6.0 });
    let fill = Color::from_rgb8(colour.rgb.red, colour.rgb.green, colour.rgb.blue).with_alpha(f32::from(colour.alpha) / 255.0);
    for (shape, bounds, inset) in [(&hexagon, swatch, SWATCH_POINT_DEPTH), (&plate, plate_bounds, 0.0)] {
        if colour.alpha < 255 {
            context.fill_shape(shape, Fill::Solid(CHECKER_LIGHT))?;
            draw_checkers(context, bounds, inset)?;
        }
        context.fill_shape(shape, Fill::Solid(fill))?;
        context.outline_shape(shape, palette.stroke_strong)?;
    }
    Ok(())
}

/// The dark squares of a checkerboard over `bounds`, kept `inset` in from its
/// sides: the hexagon's pointed ends hold none.
fn draw_checkers(context: &mut RenderContext<'_>, bounds: LogicalRect, inset: f32) -> Result<(), RenderError> {
    let inner = LogicalRect { left: bounds.left + inset, right: bounds.right - inset, ..bounds };
    context.with_clip(inner, |context| {
        let columns = (inner.width() / CHECKER_SIDE).ceil() as usize;
        let rows = (inner.height() / CHECKER_SIDE).ceil() as usize;
        for row in 0..rows {
            for column in (0..columns).filter(|column| (column + row) % 2 == 1) {
                let left = inner.left + column as f32 * CHECKER_SIDE;
                let top = inner.top + row as f32 * CHECKER_SIDE;
                let square = LogicalRect { left, top, right: left + CHECKER_SIDE, bottom: top + CHECKER_SIDE };
                context.fill_shape(&Shape::Rect(square), Fill::Solid(CHECKER_DARK))?;
            }
        }
        Ok(())
    })
}
