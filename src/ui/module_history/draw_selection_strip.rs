//! Drawing the strip that replaces the top strip while two or more entries
//! are selected: how many are, and the link that selects none. What the
//! selection can be asked to do (Remove, Delete files) has its place at the
//! count's right and is not drawn.

// -- Crate Imports --
use super::WindowTarget;
use super::draw::{Drawn, Scene};
use super::layout::Frame;
use crate::render::{Error as RenderError, Fill, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{control_plate, draw_focus_ring};
use crate::ui::copy::{HISTORY_SELECTED, HISTORY_SELECT_NONE};

/// The link's padding each side of its words.
const LINK_PADDING: f32 = 8.0;

/// Draw the strip, recording what answers.
pub(super) fn draw_selection_strip(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    frame: &Frame,
    drawn: &mut Drawn,
) -> Result<(), RenderError> {
    let palette = scene.palette;
    context.fill_rect(frame.strip_rule(), scene.divider())?;
    let words = scene.catalog.text(HISTORY_SELECT_NONE);
    let words_width = context.measure_text(words, TextStyle::Caption).width.ceil();
    let (count, link) = frame.selection_parts(words_width + LINK_PADDING * 2.0);
    let total = scene.catalog.fill(HISTORY_SELECTED, [&scene.state.selection_len().to_string()]);
    context.draw_text(&total, TextStyle::BodyStrong, count, palette.text_primary, TextAlignment::Leading)?;
    let target = WindowTarget::SelectNone;
    let (hovered, pressed) = scene.is_hot(target);
    if hovered || pressed {
        let plate = if pressed { palette.surface_pressed } else { palette.surface_control };
        context.fill_shape(&control_plate(scene.style, link, 4.0), Fill::Solid(plate))?;
    }
    let ink = if hovered || pressed { palette.text_primary } else { palette.text_secondary };
    context.draw_text(words, TextStyle::Caption, link, ink, TextAlignment::Center)?;
    if scene.shows_focus(target) {
        draw_focus_ring(context, palette, scene.style, link, 6.0)?;
    }
    drawn.hits.push((link, target));
    Ok(())
}
