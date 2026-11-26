//! What a capture would take, marked over the frozen screen. A lit window,
//! element or screen wears the accent outline, 2 DIP just outside it,
//! between a halo of `surface_base` 1 DIP each side as `halo_line` gives a
//! hairline, so it reads on white, black and an accent-coloured page; the
//! window round a lit element is traced in short accent dashes. A drawn area
//! wears a plain hairline just inside it with the halo outside, and each
//! side that snapped wears the accent, 3 DIP over the side. A held area
//! shows its eight handles; a corner dropped by Space, its pin.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::{HALO_ALPHA, InstrumentPalette};
use crate::render::{Color, Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, RenderContext, Shape};
use crate::ui::controls::centred_box;
use crate::ui::glyphs::glyph_edit::PLUS;

/// The accent outline's width, a dash and its gap in a trace, the trace's
/// alpha, a handle's side, a snapped side's width and the pin's side.
const OUTLINE: f32 = 2.0;
const DASH: f32 = 4.0;
const TRACE_ALPHA: f32 = 0.55;
const HANDLE: f32 = 10.0;
const SNAPPED: f32 = 3.0;
const PIN: f32 = 18.0;

/// One side of a rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

/// `rect` grown by `amount` on every side.
fn inflate(rect: LogicalRect, amount: f32) -> LogicalRect {
    LogicalRect { left: rect.left - amount, top: rect.top - amount, right: rect.right + amount, bottom: rect.bottom + amount }
}

/// The four bands of a frame `width` thick whose outer edge lies `out`
/// outside `rect`.
fn frame_bands(rect: LogicalRect, out: f32, width: f32) -> [LogicalRect; 4] {
    let (outer, inner) = (inflate(rect, out), inflate(rect, out - width));
    [
        LogicalRect { bottom: inner.top, ..outer },
        LogicalRect { top: inner.bottom, ..outer },
        LogicalRect { right: inner.left, top: inner.top, bottom: inner.bottom, ..outer },
        LogicalRect { left: inner.right, top: inner.top, bottom: inner.bottom, ..outer },
    ]
}

fn fill_frame(context: &mut RenderContext<'_>, rect: LogicalRect, (out, width): (f32, f32), colour: Color) -> Result<(), RenderError> {
    frame_bands(rect, out, width).into_iter().try_for_each(|band| context.fill_rect(band, colour))
}

/// A lit window, element or screen: the accent outline with its halo, and
/// the window traced round an element.
pub(in crate::ui) fn draw_lit(
    context: &mut RenderContext<'_>,
    palette: &InstrumentPalette,
    area: LogicalRect,
    trace: Option<LogicalRect>,
) -> Result<(), RenderError> {
    if let Some(window) = trace {
        draw_trace(context, palette, window)?;
    }
    let halo = palette.surface_base.with_alpha(HALO_ALPHA);
    fill_frame(context, area, (OUTLINE + 1.0, 1.0), halo)?;
    fill_frame(context, area, (OUTLINE, OUTLINE), palette.accent)?;
    fill_frame(context, area, (0.0, 1.0), halo)
}

/// A drawn area: the plain hairline inside it, the halo outside, and the
/// accent over each side in `snapped`.
pub(in crate::ui) fn draw_drawn(
    context: &mut RenderContext<'_>,
    palette: &InstrumentPalette,
    area: LogicalRect,
    snapped: &[Edge],
) -> Result<(), RenderError> {
    fill_frame(context, area, (1.0, 1.0), palette.surface_base.with_alpha(HALO_ALPHA))?;
    fill_frame(context, area, (0.0, 1.0), palette.text_primary)?;
    for edge in snapped {
        let band = match edge {
            Edge::Left => LogicalRect { left: area.left - 1.0, right: area.left - 1.0 + SNAPPED, ..inflate(area, 1.0) },
            Edge::Right => LogicalRect { left: area.right - SNAPPED + 1.0, right: area.right + 1.0, ..inflate(area, 1.0) },
            Edge::Top => LogicalRect { top: area.top - 1.0, bottom: area.top - 1.0 + SNAPPED, ..inflate(area, 1.0) },
            Edge::Bottom => LogicalRect { top: area.bottom - SNAPPED + 1.0, bottom: area.bottom + 1.0, ..inflate(area, 1.0) },
        };
        context.fill_rect(band, palette.accent)?;
    }
    Ok(())
}

/// The window round a lit element, in short dashes of the accent.
fn draw_trace(context: &mut RenderContext<'_>, palette: &InstrumentPalette, window: LogicalRect) -> Result<(), RenderError> {
    let ink = palette.accent.with_alpha(TRACE_ALPHA);
    let dashes = |from: f32, to: f32| {
        let count = ((to - from) / (DASH * 2.0)).ceil().max(0.0) as usize;
        (0..count).map(move |index| {
            let start = from + index as f32 * DASH * 2.0;
            (start, (start + DASH).min(to))
        })
    };
    for (start, end) in dashes(window.left, window.right) {
        context.fill_rect(LogicalRect { left: start, right: end, top: window.top, bottom: window.top + 1.0 }, ink)?;
        context.fill_rect(LogicalRect { left: start, right: end, top: window.bottom - 1.0, bottom: window.bottom }, ink)?;
    }
    for (start, end) in dashes(window.top, window.bottom) {
        context.fill_rect(LogicalRect { left: window.left, right: window.left + 1.0, top: start, bottom: end }, ink)?;
        context.fill_rect(LogicalRect { left: window.right - 1.0, right: window.right, top: start, bottom: end }, ink)?;
    }
    Ok(())
}

/// A held area's handles: one at each corner and the middle of each side.
pub(in crate::ui) fn draw_handles(
    context: &mut RenderContext<'_>,
    (palette, style): (&InstrumentPalette, BarStyle),
    area: LogicalRect,
) -> Result<(), RenderError> {
    let across = [area.left, (area.left + area.right) / 2.0, area.right];
    let down = [area.top, (area.top + area.bottom) / 2.0, area.bottom];
    for (column, x) in across.into_iter().enumerate() {
        for (row, y) in down.into_iter().enumerate() {
            if column == 1 && row == 1 {
                continue;
            }
            let bounds = LogicalRect { left: x - HANDLE / 2.0, top: y - HANDLE / 2.0, right: x + HANDLE / 2.0, bottom: y + HANDLE / 2.0 };
            let shape = match style {
                BarStyle::Premium => Shape::RoundedRect { bounds, radius: 2.0 },
                BarStyle::Console => Shape::Rect(bounds),
            };
            context.fill_shape(&Shape::Rect(inflate(bounds, 1.0)), Fill::Solid(palette.surface_base.with_alpha(HALO_ALPHA)))?;
            context.fill_shape(&shape, Fill::Solid(palette.accent))?;
            context.fill_shape(&Shape::Rect(inflate(bounds, -2.0)), Fill::Solid(palette.text_primary))?;
        }
    }
    Ok(())
}

/// The pin a corner dropped by Space wears, centred on it.
pub(in crate::ui) fn draw_pin(
    context: &mut RenderContext<'_>,
    (palette, style): (&InstrumentPalette, BarStyle),
    corner: LogicalPoint,
) -> Result<(), RenderError> {
    let half = PIN / 2.0;
    let bounds = LogicalRect { left: corner.x - half, top: corner.y - half, right: corner.x + half, bottom: corner.y + half };
    let (shape, finish) = match style {
        BarStyle::Premium => (Shape::RoundedRect { bounds, radius: half }, GlyphFinish::Round),
        BarStyle::Console => (Shape::Chamfer { bounds, cut: 4.0 }, GlyphFinish::Square),
    };
    context.fill_shape(&Shape::RoundedRect { bounds: inflate(bounds, 1.0), radius: half + 1.0 }, Fill::Solid(palette.surface_base.with_alpha(HALO_ALPHA)))?;
    context.fill_shape(&shape, Fill::Solid(palette.accent))?;
    context.stroke_glyph(&PLUS, centred_box(bounds, 14.0), palette.on_accent, finish)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::frame_bands;
    use crate::render::LogicalRect;

    #[test]
    fn a_frame_lies_its_distance_outside_the_area_and_covers_nothing_twice() {
        let area = LogicalRect { left: 100.0, top: 100.0, right: 300.0, bottom: 200.0 };
        let [top, bottom, left, right] = frame_bands(area, 2.0, 2.0);
        assert_eq!(top, LogicalRect { left: 98.0, top: 98.0, right: 302.0, bottom: 100.0 }, "the accent sits just outside");
        assert_eq!((bottom.top, bottom.bottom), (200.0, 202.0));
        assert_eq!((left.left, left.right, left.top, left.bottom), (98.0, 100.0, 100.0, 200.0), "the sides fit between");
        assert_eq!((right.left, right.right), (300.0, 302.0));
        let [inside, ..] = frame_bands(area, 0.0, 1.0);
        assert_eq!((inside.top, inside.bottom), (100.0, 101.0), "a hairline just inside");
    }
}
