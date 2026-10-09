//! The accent swatches: a flat-top hexagon per curated accent with its name
//! under it, then Custom, an empty hexagon with a plus. The chosen one wears a
//! neutral ring, so it reads on every accent. Identity glyphs never chamfer,
//! so console draws them the same. They wrap to further lines in a narrow
//! column.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::glyphs::glyph_edit;

pub(in crate::ui) const SWATCH_CELL_WIDTH: f32 = 64.0;
pub(in crate::ui) const SWATCH_GAP: f32 = 8.0;
pub(in crate::ui) const SWATCHES_HEIGHT: f32 = 56.0;

/// One swatch: its name, and its colour, or `None` for Custom.
pub(in crate::ui) struct Swatch<'a> {
    pub(in crate::ui) name: &'a str,
    pub(in crate::ui) colour: Option<Color>,
}

/// How many swatches a line holds in `room`; never none.
fn per_line(room: f32) -> usize {
    (((room + SWATCH_GAP) / (SWATCH_CELL_WIDTH + SWATCH_GAP)).floor() as usize).max(1)
}

/// The cells of `count` swatches from `left` and `top`, in lines that fit
/// `room`.
pub(in crate::ui) fn swatch_cells(
    left: f32,
    top: f32,
    count: usize,
    room: f32,
) -> Vec<LogicalRect> {
    let per_line = per_line(room);
    (0..count)
        .map(|index| {
            let cell_left = left + (index % per_line) as f32 * (SWATCH_CELL_WIDTH + SWATCH_GAP);
            let cell_top = top + (index / per_line) as f32 * (SWATCHES_HEIGHT + SWATCH_GAP);
            LogicalRect {
                left: cell_left,
                top: cell_top,
                right: cell_left + SWATCH_CELL_WIDTH,
                bottom: cell_top + SWATCHES_HEIGHT,
            }
        })
        .collect()
}

/// The width and height `count` swatches take in lines that fit `room`.
pub(in crate::ui) fn swatches_size(count: usize, room: f32) -> (f32, f32) {
    let per_line = per_line(room).min(count.max(1));
    let lines = count.div_ceil(per_line).max(1) as f32;
    (
        per_line as f32 * SWATCH_CELL_WIDTH + (per_line - 1) as f32 * SWATCH_GAP,
        lines * SWATCHES_HEIGHT + (lines - 1.0) * SWATCH_GAP,
    )
}

/// Draw the swatches in `cells`, `chosen` ringed and `hovered` named in the
/// primary text colour.
pub(in crate::ui) fn draw_swatches(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    cells: &[LogicalRect],
    swatches: &[Swatch<'_>],
    chosen: Option<usize>,
    hovered: Option<usize>,
    disabled: bool,
) -> Result<(), RenderError> {
    for (index, (cell, swatch)) in cells.iter().zip(swatches).enumerate() {
        let center = (cell.left + cell.right) / 2.0;
        let hexagon_bounds = LogicalRect {
            left: center - 16.0,
            top: cell.top + 4.0,
            right: center + 16.0,
            bottom: cell.top + 32.0,
        };
        let hexagon = Shape::Hexagon {
            bounds: hexagon_bounds,
            point_depth: 8.0,
            axis: ShapeAxis::Horizontal,
        };
        match swatch.colour {
            Some(colour) => context.fill_shape(&hexagon, Fill::Solid(colour))?,
            None => {
                context.outline_shape(&hexagon, palette.stroke_strong)?;
                let plus = LogicalRect {
                    left: center - 6.0,
                    top: hexagon_bounds.top + 8.0,
                    right: center + 6.0,
                    bottom: hexagon_bounds.top + 20.0,
                };
                let finish = crate::render::GlyphFinish::Round;
                context.stroke_glyph(&glyph_edit::PLUS, plus, palette.text_secondary, finish)?;
            }
        }
        let is_chosen = chosen == Some(index);
        if is_chosen {
            let ring = Shape::Hexagon {
                bounds: LogicalRect {
                    left: hexagon_bounds.left - 4.0,
                    top: hexagon_bounds.top - 4.0,
                    right: hexagon_bounds.right + 4.0,
                    bottom: hexagon_bounds.bottom + 4.0,
                },
                point_depth: 10.0,
                axis: ShapeAxis::Horizontal,
            };
            let ring_colour = if disabled {
                palette.text_disabled
            } else {
                palette.text_primary
            };
            context.stroke_shape(&ring, 2.0, ring_colour)?;
        }
        let ink = if is_chosen || hovered == Some(index) {
            palette.text_primary
        } else {
            palette.text_tertiary
        };
        let name_box = LogicalRect {
            top: cell.top + 38.0,
            bottom: cell.bottom,
            ..*cell
        };
        context.draw_text(
            swatch.name,
            TextStyle::Caption,
            name_box,
            ink,
            TextAlignment::Center,
        )?;
    }
    Ok(())
}
