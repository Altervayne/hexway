//! A button of the caption Hexway draws in place of Windows' own: a 46 DIP
//! cell with its plate under the pointer, Close's in the critical colour as
//! every Windows close does, and its glyph drawn in device pixels. An
//! inactive window dims the glyphs.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Glyph, GlyphFinish, GlyphStep, LogicalRect, RenderContext, Shape};
use crate::ui::glyphs::glyph_edit;

/// What a caption button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum CaptionGlyph {
    Minimize,
    /// Maximize, or Restore while the window is maximized.
    Maximize { maximized: bool },
    Close,
}

/// How a caption button draws now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct CaptionButtonState {
    pub(in crate::ui) hovered: bool,
    pub(in crate::ui) pressed: bool,
    /// The window is the one in front.
    pub(in crate::ui) active: bool,
}

/// Draw the caption button `glyph` in `cell`.
pub(in crate::ui) fn draw_caption_button(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    cell: LogicalRect,
    glyph: CaptionGlyph,
    state: CaptionButtonState,
) -> Result<(), RenderError> {
    let close = glyph == CaptionGlyph::Close;
    let plate = match (close, state.pressed, state.hovered) {
        (true, true, _) => Some(palette.status_critical.with_alpha(0.8)),
        (true, false, true) => Some(palette.status_critical),
        (false, true, _) => Some(palette.surface_pressed),
        (false, false, true) => Some(palette.surface_control),
        _ => None,
    };
    if let Some(plate) = plate {
        context.fill_rect(cell, plate)?;
    }
    let ink = if close && (state.hovered || state.pressed) {
        palette.text_primary
    } else if state.active {
        palette.text_secondary
    } else {
        palette.text_tertiary
    };
    let scale = context.dpi_scale();
    let pixel = scale.device_pixel();
    let center_x = scale.snap((cell.left + cell.right) / 2.0);
    let center_y = scale.snap((cell.top + cell.bottom) / 2.0);
    let square = LogicalRect {
        left: center_x - 5.0,
        top: center_y - 5.0,
        right: center_x + 5.0,
        bottom: center_y + 5.0,
    };
    match glyph {
        CaptionGlyph::Minimize => context.fill_rect(
            LogicalRect {
                top: center_y,
                bottom: center_y + pixel,
                ..square
            },
            ink,
        ),
        CaptionGlyph::Maximize { maximized: true } => {
            let front = LogicalRect {
                left: square.left,
                top: square.top + 2.0,
                right: square.right - 2.0,
                bottom: square.bottom,
            };
            context.outline_shape(&Shape::Rect(front), ink)?;
            let back_top = LogicalRect {
                left: square.left + 2.0,
                top: square.top,
                right: square.right,
                bottom: square.top + pixel,
            };
            context.fill_rect(back_top, ink)?;
            let back_side = LogicalRect {
                left: square.right - pixel,
                top: square.top,
                right: square.right,
                bottom: square.bottom - 2.0,
            };
            context.fill_rect(back_side, ink)
        }
        CaptionGlyph::Maximize { maximized: false } => context.outline_shape(&Shape::Rect(square), ink),
        CaptionGlyph::Close => context.stroke_glyph_at(
            &glyph_edit::CLOSE,
            box_spanning(&glyph_edit::CLOSE, square),
            ink,
            GlyphFinish::Square,
            pixel,
        ),
    }
}

/// The box to draw `glyph` in so its strokes span exactly `square`, as the
/// other caption glyphs do: the drawing covers only part of its canvas.
fn box_spanning(glyph: &Glyph, square: LogicalRect) -> LogicalRect {
    let (low, high) = glyph
        .steps
        .iter()
        .filter_map(|step| match *step {
            GlyphStep::Move(x, y) | GlyphStep::Line(x, y) => Some((x, y)),
            _ => None,
        })
        .fold((glyph.canvas, 0.0_f32), |(low, high), (x, y)| {
            (low.min(x).min(y), high.max(x).max(y))
        });
    if high <= low {
        return square;
    }
    let unit = square.width() / (high - low);
    let left = square.left - low * unit;
    let top = square.top - low * unit;
    LogicalRect {
        left,
        top,
        right: left + glyph.canvas * unit,
        bottom: top + glyph.canvas * unit,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::box_spanning;
    use crate::render::LogicalRect;
    use crate::ui::glyphs::glyph_edit;

    #[test]
    fn the_close_cross_spans_the_same_square_as_its_neighbours() {
        let square = LogicalRect {
            left: 100.0,
            top: 40.0,
            right: 110.0,
            bottom: 50.0,
        };
        let drawn = box_spanning(&glyph_edit::CLOSE, square);
        assert_eq!(
            drawn,
            LogicalRect {
                left: 95.0,
                top: 35.0,
                right: 115.0,
                bottom: 55.0,
            },
            "the cross's 5 to 15 on its 20 canvas lands on the 10 DIP square"
        );
    }
}
