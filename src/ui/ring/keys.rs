//! What a ring shows for the keys: the number that picks each item, on a key
//! chip at the top of its cell.

// -- Crate Imports --
use super::RingStage;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, RenderContext, TextStyle};
use crate::ring::Cell;
use crate::ui::controls::{ChipLook, chip_chord, chord_width};
use crate::ui::copy::KeyPart;

/// How far above its cell's centre a chip is centred, clear of the icon.
const RISE: f32 = 35.0;

/// The middle of a chip above a cell centred at `y`, for a ring `size` times
/// the medium one: the icon under it is as big in a small ring.
pub(super) fn number_middle(y: f32, size: f32) -> f32 {
    y - RISE * size.max(1.0)
}

/// Draw the number that picks slot `index` on its cell.
pub(super) fn draw_number(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    stage: &RingStage,
    (cell, index): (&Cell, usize),
) -> Result<(), RenderError> {
    let centre = stage.point(cell.centre);
    let number = [KeyPart { text: (index + 1).to_string(), pointer: None }];
    let width = chord_width(&number, &|text, style: TextStyle| context.measure_text(text, style).width);
    let at = (centre.x - width / 2.0, number_middle(centre.y, stage.size));
    chip_chord(context, (palette, style), &number, at, ChipLook::BAR)?;
    Ok(())
}
