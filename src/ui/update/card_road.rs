//! The way from the version running to the new one: the logo, the version, a
//! line and the new version in its hexagon. The line is the state: it fills,
//! stops or breaks, and the hexagon fills when the file is there.

// -- Crate Imports --
use super::card_words::Road;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle,
};
use crate::ui::glyphs::draw_logo;
use crate::ui::glyphs::glyph_edit::CLOSE;

/// The row's height, its logo's side, the gaps round the version running, the
/// hexagon and how deep its points are.
pub(super) const ROAD_HEIGHT: f32 = 40.0;
const LOGO: f32 = 40.0;
const GAPS: (f32, f32) = (10.0, 12.0);
const HEXAGON: (f32, f32) = (84.0, 36.0);
const POINT: f32 = 11.0;
/// How far before the hexagon a stopped line ends, half the gap of a broken
/// one, and its cross.
const STOP: f32 = 28.0;
const BREAK: f32 = 14.0;
const CROSS: f32 = 16.0;

/// Draw the way in `row`.
pub(super) fn draw_road(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    (running, version): (&str, &str),
    road: Road,
    row: LogicalRect,
) -> Result<(), RenderError> {
    let middle = (row.top + row.bottom) / 2.0;
    let across = |left: f32, right: f32, height: f32| LogicalRect {
        left,
        top: middle - height / 2.0,
        right,
        bottom: middle + height / 2.0,
    };
    draw_logo(context, across(row.left, row.left + LOGO, LOGO), &palette.logo, 1.0)?;
    let from = row.left + LOGO + GAPS.0;
    let words = context.measure_text(running, TextStyle::Body).width.ceil();
    context.draw_text(running, TextStyle::Body, across(from, from + words + 1.0, 20.0), palette.text_secondary, TextAlignment::Leading)?;
    let (start, end) = (from + words + GAPS.1, row.right - HEXAGON.0);
    // The line meets the hexagon's point, half its outline in.
    let (way, tip) = (end - start, 1.0);
    let line = across(start, end + tip, 2.0);
    match road {
        Road::Open => context.fill_rect(line, palette.stroke_strong)?,
        Road::Filled(share) => {
            context.fill_rect(line, palette.stroke_strong)?;
            context.fill_rect(across(start, start + way * share.clamp(0.0, 1.0), 4.0), palette.accent)?;
        }
        Road::Arrived => context.fill_rect(across(start, end + tip, 4.0), palette.accent)?,
        Road::Stopped => {
            context.fill_rect(across(start, end - STOP, 4.0), palette.accent)?;
            for right in [16.0, 10.0] {
                context.fill_rect(across(end - right - 3.0, end - right, 12.0), palette.text_primary)?;
            }
        }
        Road::Broken => {
            let centre = (start + end) / 2.0;
            context.fill_rect(LogicalRect { right: centre - BREAK, ..line }, palette.stroke_strong)?;
            context.fill_rect(LogicalRect { left: centre + BREAK, ..line }, palette.stroke_strong)?;
            let finish = if style == BarStyle::Premium { GlyphFinish::Round } else { GlyphFinish::Square };
            let cross = across(centre - CROSS / 2.0, centre + CROSS / 2.0, CROSS);
            context.stroke_glyph(&CLOSE, cross, palette.written.critical, finish)?;
        }
    }
    let bounds = across(end + 1.0, row.right - 1.0, HEXAGON.1 - 2.0);
    let hexagon = Shape::Hexagon { bounds, point_depth: POINT, axis: ShapeAxis::Horizontal };
    let ink = if road == Road::Arrived { palette.on_accent } else { palette.text_primary };
    if road == Road::Arrived {
        context.fill_shape(&hexagon, Fill::Solid(palette.accent))?;
    }
    let outline = if road == Road::Broken { palette.stroke_strong } else { palette.accent };
    context.stroke_shape(&hexagon, 1.5, outline)?;
    context.draw_text(version, TextStyle::NameRow, across(end, row.right, 22.0), ink, TextAlignment::Center)
}
