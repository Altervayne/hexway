//! The media controls on a vertical bar. Slim, the art square alone, its
//! progress line two DIPs under the art inside the square. Wide, a card (the
//! art, the title over the artist, the three buttons in a row, the progress
//! line at its foot) or, once the bar is tight, a row: the art, the title on
//! one line, then play. Text never rotates and the timeline runs left to
//! right on every edge.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::progress::{draw_progress, fill_length};
use super::{ChipParts, MediaChipState};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::{BarSpec, MediaFit};

/// The words of a Wide card or row.
pub(super) fn draw_wide_words(
    context: &mut RenderContext<'_>,
    parts: &ChipParts,
    fit: MediaFit,
    state: &MediaChipState,
    palette: &Palette,
) -> Result<(), RenderError> {
    let Some(shown) = &state.shown else {
        return Ok(());
    };
    let (left, top) = (parts.title.left, parts.title.top);
    if fit == MediaFit::Full {
        let line = |offset: f32, height: f32| LogicalRect {
            left: left + 64.0,
            top: top + offset,
            right: left + 216.0,
            bottom: top + offset + height,
        };
        context.draw_text(shown.title.as_str(), TextStyle::BodyStrong, line(12.0, 20.0), palette.text_primary, TextAlignment::Leading)?;
        return context.draw_text(shown.artist.as_str(), TextStyle::Caption, line(32.0, 16.0), palette.text_secondary, TextAlignment::Leading);
    }
    let line = LogicalRect {
        left: left + 40.0,
        top: top + 10.0,
        right: left + 180.0,
        bottom: top + 30.0,
    };
    context.draw_text(shown.title.as_str(), TextStyle::BodyStrong, line, palette.text_primary, TextAlignment::Leading)
}

/// The progress line inside a slim square or at the foot of a Wide card.
pub(super) fn draw_inner_progress(
    context: &mut RenderContext<'_>,
    spec: &BarSpec,
    bounds: LogicalRect,
    fit: MediaFit,
    state: &MediaChipState,
    palette: &Palette,
    now: Instant,
) -> Result<(), RenderError> {
    let line = if spec.is_slim() {
        LogicalRect {
            left: bounds.left + 4.0,
            top: bounds.top + 37.0,
            right: bounds.left + 36.0,
            bottom: bounds.top + 39.0,
        }
    } else if fit == MediaFit::Full {
        LogicalRect {
            left: bounds.left + 8.0,
            top: bounds.top + 100.0,
            right: bounds.left + 216.0,
            bottom: bounds.top + 102.0,
        }
    } else {
        state.drawn_fill.set(None);
        return Ok(());
    };
    let timeline = state.shown.as_ref().and_then(|shown| shown.timeline.as_ref());
    let fill = fill_length(timeline, now, line.width());
    state.drawn_fill.set(fill);
    match fill {
        Some(fill) => draw_progress(context, line, fill, palette),
        None => Ok(()),
    }
}
