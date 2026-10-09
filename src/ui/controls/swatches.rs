//! The accent swatches: a flat-top hexagon per curated accent with its name
//! under it, then Custom, an empty hexagon with a plus. The chosen one wears a
//! neutral ring, so it reads on every accent. Identity glyphs never chamfer,
//! so console draws them the same. The curated accents share one cell, as
//! wide as their widest name needs and 64 at the least, so their hexagons keep
//! one pitch; Custom sits 16 after them in a cell of its own measured width.
//! They flow to further lines in a narrow column.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::glyphs::glyph_edit;

/// The narrowest a cell is, and the room either side of its name.
pub(in crate::ui) const SWATCH_CELL_WIDTH: f32 = 64.0;
const NAME_PADDING: f32 = 4.0;
pub(in crate::ui) const SWATCH_GAP: f32 = 8.0;
pub(in crate::ui) const SWATCHES_HEIGHT: f32 = 56.0;

/// One swatch: its name, and its colour, or `None` for Custom.
pub(in crate::ui) struct Swatch<'a> {
    pub(in crate::ui) name: &'a str,
    pub(in crate::ui) colour: Option<Color>,
}

/// A cell's width for names `widest` wide at most, rounded up to 4.
pub(in crate::ui) fn swatch_cell_width(widest: f32) -> f32 {
    (((widest + NAME_PADDING * 2.0) / 4.0).ceil() * 4.0).max(SWATCH_CELL_WIDTH)
}

/// The cells from `left` and `top` for `cells`, each a width and the gap
/// before it, flowing onto further lines, 8 below, when one passes `room`.
pub(in crate::ui) fn swatch_cells(
    (left, top): (f32, f32),
    cells: &[(f32, f32)],
    room: f32,
) -> Vec<LogicalRect> {
    let mut placed: Vec<LogicalRect> = Vec::with_capacity(cells.len());
    let (mut x, mut y) = (left, top);
    for &(width, gap) in cells {
        if let Some(last) = placed.last() {
            x = last.right + gap;
            if x + width > left + room {
                x = left;
                y += SWATCHES_HEIGHT + SWATCH_GAP;
            }
        }
        placed.push(LogicalRect {
            left: x,
            top: y,
            right: x + width,
            bottom: y + SWATCHES_HEIGHT,
        });
    }
    placed
}

/// The width and height `cells` take in lines that fit `room`.
pub(in crate::ui) fn swatches_size(cells: &[(f32, f32)], room: f32) -> (f32, f32) {
    let placed = swatch_cells((0.0, 0.0), cells, room);
    let width = placed.iter().map(|cell| cell.right).fold(0.0, f32::max);
    let height = placed
        .iter()
        .map(|cell| cell.bottom)
        .fold(SWATCHES_HEIGHT, f32::max);
    (width, height)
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
