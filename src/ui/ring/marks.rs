//! What a ring shows while it is being changed: each free slot says it takes
//! an item, the chosen slot and the one a drop would land on are outlined in
//! the accent.

// -- Crate Imports --
use super::draw::draw_item;
use super::plate::{PlateState, cell_shape, draw_cell};
use super::{RingFace, RingStage};
use super::signposts::words_box;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ring::Cell;
use crate::ui::glyphs::glyph_edit::PLUS;

const CHOSEN_WIDTH: f32 = 2.0;
const TARGET_WIDTH: f32 = 3.0;
const PLUS_SIDE: f32 = 16.0;
const LINE: f32 = 14.0;

/// The marks on a ring being changed, by cell.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RingMarks<'a> {
    /// The cell whose item the card's strip acts on.
    pub(crate) chosen: Option<usize>,
    /// The cell a drop would land on.
    pub(crate) target: Option<usize>,
    /// The cell whose item is carried off.
    pub(crate) moving: Option<usize>,
    /// What a free slot says under its plus.
    pub(crate) add_here: &'a str,
}

impl RingMarks<'_> {
    pub(super) fn draw(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        style: BarStyle,
        (stage, cell): (&RingStage, &Cell),
        index: usize,
    ) -> Result<(), RenderError> {
        let width = match () {
            () if self.target == Some(index) => TARGET_WIDTH,
            () if self.chosen == Some(index) => CHOSEN_WIDTH,
            () => return Ok(()),
        };
        context.stroke_shape(&cell_shape(style, stage, cell), width, palette.accent)
    }
}

/// A plus and `words` in the free cell: stacked on a hexagon, side by side on
/// a signpost's plate.
pub(super) fn draw_add_here(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    (stage, cell): (&RingStage, &Cell),
    words: &str,
) -> Result<(), RenderError> {
    let area = stage.rect(cell.content);
    let finish = match style {
        BarStyle::Premium => GlyphFinish::Round,
        BarStyle::Console => GlyphFinish::Square,
    };
    let (x, y) = ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0);
    let ink = palette.text_secondary;
    let (plus, text, alignment) = if cell.spoke.is_some() {
        let words = words_box(area, true, false);
        let left = words.left - PLUS_SIDE - 8.0;
        let plus = LogicalRect { left, top: y - PLUS_SIDE / 2.0, right: left + PLUS_SIDE, bottom: y + PLUS_SIDE / 2.0 };
        (plus, words, TextAlignment::Leading)
    } else {
        let top = y - (PLUS_SIDE + LINE) / 2.0;
        let plus = LogicalRect { left: x - PLUS_SIDE / 2.0, top, right: x + PLUS_SIDE / 2.0, bottom: top + PLUS_SIDE };
        (plus, LogicalRect { top: plus.bottom, bottom: plus.bottom + LINE, ..area }, TextAlignment::Center)
    };
    context.stroke_glyph(&PLUS, plus, ink, finish)?;
    context.draw_text(words, TextStyle::Readout, text, ink, alignment)
}

/// One cell by itself, with its item or free: the one carried under the
/// pointer.
pub(crate) fn draw_cell_alone(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    face: Option<&RingFace>,
    (stage, cell): (&RingStage, &Cell),
) -> Result<(), RenderError> {
    let state = face.map_or(PlateState::Empty, |_| PlateState::Rest);
    draw_cell(context, palette, style, (stage, cell), state, 1.0)?;
    match face {
        Some(face) => draw_item(context, palette, style, (face, state), stage, cell, 1.0),
        None => Ok(()),
    }
}
