//! What a ring shows for the keys: the number that picks each item, on a key
//! chip at the top of its cell, or at its signpost's corner.

// -- Crate Imports --
use super::RingStage;
use super::signposts::words_box;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, RenderContext, TextStyle};
use crate::ring::Cell;
use crate::ui::controls::{ChipLook, chip_chord, chord_width};
use crate::ui::copy::KeyPart;

/// How far above its cell's centre a chip is centred, clear of the icon.
const RISE: f32 = 35.0;

/// A chip's height.
const CHIP: f32 = 18.0;

/// The middle of a chip above a cell centred at `y`, for a ring `size` times
/// the medium one: the icon under it is as big in a small ring.
pub(super) fn number_middle(y: f32, size: f32) -> f32 {
    y - RISE * size.max(1.0)
}

/// How far over its signpost's corner a chip starts, a little further out where
/// it would cover the icon.
const CORNER: f32 = 6.0;

/// Where a chip `width` wide starts on `cell`: its left and its middle.
pub(super) fn number_place(stage: &RingStage, cell: &Cell, width: f32) -> LogicalPoint {
    if cell.spoke.is_none() {
        let centre = stage.point(cell.centre);
        return LogicalPoint { x: centre.x - width / 2.0, y: number_middle(centre.y, stage.size) };
    }
    let (plate, over) = (stage.rect(cell.content), CORNER * stage.size);
    let icon = words_box(plate, false, false).left;
    LogicalPoint { x: (plate.left - over).min(icon - width), y: plate.top - over + CHIP / 2.0 }
}

/// Draw the number that picks slot `index` on its cell.
pub(super) fn draw_number(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    stage: &RingStage,
    (cell, index): (&Cell, usize),
) -> Result<(), RenderError> {
    let number = [KeyPart { text: (index + 1).to_string(), pointer: None }];
    let width = chord_width(&number, &|text, style: TextStyle| context.measure_text(text, style).width);
    let at = number_place(stage, cell, width);
    chip_chord(context, (palette, style), &number, (at.x, at.y), ChipLook::BAR)?;
    Ok(())
}
