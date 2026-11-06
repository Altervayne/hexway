//! Swap, between the rows, and Copy, the accent button under the echo line
//! with its right edge on the column's. Copy dims and takes no click while
//! there is no result; just after a copy its glyph is the check.

// -- Crate Imports --
use super::page::{COPY_HEIGHT, COPY_MINIMUM_WIDTH, COPY_PADDING, COPY_TOP, PAGE_RIGHT, SWAP_BUTTON};
use super::window::{ConverterTarget, Drawn, Scene};
use crate::locale::TextKey;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::draw_focus_ring;
use crate::ui::glyphs::glyph_edit::CHECK;
use crate::ui::glyphs::glyph_instruments::SWAP;
use crate::ui::glyphs::glyph_tools::DUPLICATE;

const COPY: TextKey = TextKey::new("converter.copy");

/// A button's glyph, and the gap between Copy's glyph and its word.
const GLYPH_SIDE: f32 = 16.0;
const GLYPH_GAP: f32 = 6.0;

/// Swap: the swap glyph on a control plate.
pub(super) fn draw_swap(context: &mut RenderContext<'_>, scene: &Scene<'_>, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let bounds = SWAP_BUTTON;
    let target = ConverterTarget::Swap;
    let (hovered, pressed) = scene.is_hot(target);
    let hot = hovered || pressed;
    let fill = if hot { palette.surface_pressed } else { palette.surface_control };
    context.fill_shape(&scene.shape(bounds), Fill::Solid(fill))?;
    context.outline_shape(&scene.shape(bounds), palette.stroke_subtle)?;
    let ink = if hot { palette.text_primary } else { palette.text_secondary };
    context.stroke_glyph(&SWAP, centred(bounds, bounds.left + (bounds.width() - GLYPH_SIDE) / 2.0), ink, scene.finish())?;
    if scene.shows_focus(target) {
        draw_focus_ring(context, palette, scene.style, bounds, scene.radius())?;
    }
    drawn.hits.push((bounds, target));
    Ok(())
}

/// Copy: the copy glyph, or the check just after a copy, then its word.
pub(super) fn draw_copy(context: &mut RenderContext<'_>, scene: &Scene<'_>, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let label = scene.catalog.text(COPY);
    let label_width = context.measure_text(label, TextStyle::BodyStrong).width.ceil();
    let content = GLYPH_SIDE + GLYPH_GAP + label_width;
    let width = (content + COPY_PADDING * 2.0).max(COPY_MINIMUM_WIDTH);
    let bounds = LogicalRect { left: PAGE_RIGHT - width, top: COPY_TOP, right: PAGE_RIGHT, bottom: COPY_TOP + COPY_HEIGHT };
    let target = ConverterTarget::Copy;
    let enabled = scene.state.model.copy_text(scene.catalog).is_some();
    let (hovered, pressed) = scene.is_hot(target);
    let copied = enabled && scene.copied && scene.state.copied_row.is_none();
    let (fill, ink) = match enabled {
        true if pressed => (palette.accent_pressed, palette.on_accent),
        true if hovered && !copied => (palette.accent_hover, palette.on_accent),
        true => (palette.accent, palette.on_accent),
        false => (palette.surface_control, palette.text_disabled),
    };
    context.fill_shape(&scene.shape(bounds), Fill::Solid(fill))?;
    if !enabled {
        context.outline_shape(&scene.shape(bounds), palette.stroke_subtle)?;
    }
    let left = (bounds.left + bounds.right - content) / 2.0;
    let glyph = if copied { &CHECK } else { &DUPLICATE };
    context.stroke_glyph(glyph, centred(bounds, left), ink, scene.finish())?;
    let text = LogicalRect { left: left + GLYPH_SIDE + GLYPH_GAP, right: bounds.right, ..bounds };
    context.draw_text(label, TextStyle::BodyStrong, text, ink, TextAlignment::Leading)?;
    if scene.shows_focus(target) {
        draw_focus_ring(context, palette, scene.style, bounds, scene.radius())?;
    }
    if enabled {
        drawn.hits.push((bounds, target));
    }
    Ok(())
}

/// A glyph's box from `left`, centred on `bounds`' height.
fn centred(bounds: LogicalRect, left: f32) -> LogicalRect {
    let top = (bounds.top + bounds.bottom - GLYPH_SIDE) / 2.0;
    LogicalRect { left, top, right: left + GLYPH_SIDE, bottom: top + GLYPH_SIDE }
}
