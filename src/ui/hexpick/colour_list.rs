//! The favourites and the history as one scrolling list: a header for each
//! group, then a row for each colour. A row is a hexagon swatch and the colour
//! in the copy format; a click makes it the colour shown, Shift+click the
//! colour it is set against (marked B), and the hexagon at the row's end
//! stars it, filling with the accent. The history's header carries Clear
//! history, which asks inline first and keeps the favourites.

// -- Crate Imports --
use super::history_window::{Drawn, Group, HistoryTarget, Scene, colour_in_format, rgb};
use crate::config::HexColour;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle,
};
use crate::ui::settings_copy as copy;

/// A colour row's height and a group header's.
pub const ROW_HEIGHT: f32 = 32.0;
pub const HEADER_HEIGHT: f32 = 28.0;
/// The line the clear question takes, and the empty history's.
const ASK_HEIGHT: f32 = 20.0;
const EMPTY_HEIGHT: f32 = 36.0;

/// How tall the list is when it holds `favourites` and `history` colours,
/// and whether its clear question shows.
pub fn list_height(favourites: usize, history: usize, asking: bool) -> f32 {
    let favourites_part = if favourites > 0 { HEADER_HEIGHT + ROW_HEIGHT * favourites as f32 } else { 0.0 };
    let ask = if asking { ASK_HEIGHT } else { 0.0 };
    let body = if history > 0 { ROW_HEIGHT * history as f32 } else { EMPTY_HEIGHT };
    favourites_part + HEADER_HEIGHT + ask + body
}

/// Draw the list inside its clip, recording each row's hits; returns the
/// height of all of it, which the scroll runs over.
pub(super) fn draw_colour_list(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    drawn: &mut Drawn,
) -> Result<f32, RenderError> {
    let facts = scene.facts;
    let height = list_height(facts.favourites.len(), facts.history.len(), scene.state.asking);
    let list = scene.list();
    context.with_clip(list, |context| {
        let mut top = list.top - scene.scroll;
        if !facts.favourites.is_empty() {
            draw_header(context, scene, drawn, top, copy::HISTORY_FAVOURITES, false)?;
            top += HEADER_HEIGHT;
            for colour in &facts.favourites {
                draw_row(context, scene, drawn, top, (Group::Favourites, *colour))?;
                top += ROW_HEIGHT;
            }
        }
        draw_header(context, scene, drawn, top, copy::HISTORY_HISTORY, true)?;
        top += HEADER_HEIGHT;
        if scene.state.asking {
            let line = LogicalRect { left: list.left + 8.0, top, right: list.right, bottom: top + ASK_HEIGHT };
            let ask = scene.catalog.text(copy::HISTORY_CLEAR_ASK);
            context.draw_text(ask, TextStyle::Caption, line, scene.palette.text_primary, TextAlignment::Leading)?;
            top += ASK_HEIGHT;
        }
        if facts.history.is_empty() {
            let line = LogicalRect { left: list.left + 8.0, top, right: list.right, bottom: top + EMPTY_HEIGHT };
            let words = scene.catalog.text(copy::HISTORY_EMPTY);
            return context.draw_text(words, TextStyle::Caption, line, scene.palette.text_tertiary, TextAlignment::Leading);
        }
        for colour in &facts.history {
            draw_row(context, scene, drawn, top, (Group::History, *colour))?;
            top += ROW_HEIGHT;
        }
        Ok(())
    })?;
    Ok(height)
}

/// A group's header: its name in capitals' place, a rule, and for the
/// history the clear action.
fn draw_header(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    drawn: &mut Drawn,
    top: f32,
    name: crate::locale::TextKey,
    with_clear: bool,
) -> Result<(), RenderError> {
    let palette = scene.palette;
    let list = scene.list();
    let band = LogicalRect { left: list.left, top, right: list.right, bottom: top + HEADER_HEIGHT };
    let text = scene.catalog.text(name);
    let width = context.measure_text(text, TextStyle::Label).width.ceil();
    context.draw_text(text, TextStyle::Label, band, palette.text_secondary, TextAlignment::Leading)?;
    let mut rule_right = band.right;
    if with_clear {
        rule_right = draw_clear_actions(context, scene, drawn, band)?;
    }
    let rule = LogicalRect { left: band.left + width + 12.0, top: band.top + 14.0, right: rule_right - 12.0, bottom: band.top + 15.0 };
    if rule.right > rule.left {
        context.fill_rect(rule, palette.stroke_subtle)?;
    }
    Ok(())
}

/// Clear history, or its Clear and Cancel while it asks, at the header's end;
/// returns where the rule must stop.
fn draw_clear_actions(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    drawn: &mut Drawn,
    band: LogicalRect,
) -> Result<f32, RenderError> {
    let palette = scene.palette;
    let has_history = !scene.facts.history.is_empty();
    let actions: Vec<(HistoryTarget, &str)> = if scene.state.asking {
        vec![
            (HistoryTarget::ClearYes, scene.catalog.text(copy::HISTORY_CLEAR)),
            (HistoryTarget::ClearNo, scene.catalog.text(copy::HISTORY_CANCEL)),
        ]
    } else {
        vec![(HistoryTarget::ClearAsk, scene.catalog.text(copy::HISTORY_CLEAR_HISTORY))]
    };
    let mut right = band.right;
    for (target, text) in actions.into_iter().rev() {
        let width = context.measure_text(text, TextStyle::Caption).width.ceil() + 12.0;
        let cell = LogicalRect { left: right - width, top: band.top + 2.0, right, bottom: band.bottom - 2.0 };
        let (hovered, _) = scene.is_hot(target);
        let ink = if !has_history {
            palette.text_disabled
        } else if hovered {
            palette.text_primary
        } else {
            palette.text_secondary
        };
        context.draw_text(text, TextStyle::Caption, cell, ink, TextAlignment::Center)?;
        if scene.focus_visible && scene.focus == Some(target) {
            crate::ui::controls::draw_focus_ring(context, palette, scene.style, cell, 4.0)?;
        }
        if has_history {
            drawn.hits.push((cell, target));
        }
        right = cell.left;
    }
    Ok(right)
}

/// One colour's row, at `top`, in `group`.
fn draw_row(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    drawn: &mut Drawn,
    top: f32,
    (group, colour): (Group, HexColour),
) -> Result<(), RenderError> {
    let palette = scene.palette;
    let list = scene.list();
    let row = LogicalRect { left: list.left, top, right: list.right, bottom: top + ROW_HEIGHT };
    if row.bottom < list.top || row.top > list.bottom {
        return Ok(());
    }
    let radius = if scene.radius() > 0.0 { 6.0 } else { 0.0 };
    let (row_target, star_target) = (HistoryTarget::Colour(group, colour), HistoryTarget::Star(group, colour));
    let shown = scene.state.current == Some(colour);
    if shown {
        context.fill_shape(&Shape::RoundedRect { bounds: row, radius }, Fill::Solid(palette.accent_wash))?;
        let bar = LogicalRect { left: row.left, top: row.top + 8.0, right: row.left + 3.0, bottom: row.top + 24.0 };
        context.fill_rect(bar, palette.accent)?;
    } else if scene.hover == Some(row_target) || scene.hover == Some(star_target) {
        context.fill_shape(&Shape::RoundedRect { bounds: row, radius }, Fill::Solid(palette.surface_control))?;
    }
    let swatch = LogicalRect { left: row.left + 8.0, top: row.top + 7.5, right: row.left + 28.0, bottom: row.top + 24.5 };
    let hexagon = Shape::Hexagon { bounds: swatch, point_depth: 5.0, axis: ShapeAxis::Horizontal };
    context.fill_shape(&hexagon, Fill::Solid(rgb(colour)))?;
    if u32::from(colour.red) + u32::from(colour.green) + u32::from(colour.blue) < 60 {
        context.outline_shape(&hexagon, palette.stroke_strong)?;
    }
    let text = colour_in_format(scene.facts.settings.picker.copy_format, colour);
    let value = LogicalRect { left: row.left + 36.0, right: row.right - 64.0, ..row };
    context.draw_text(&text, TextStyle::Body, value, palette.text_primary, TextAlignment::Leading)?;
    if scene.state.second == Some(colour) {
        let tag = LogicalRect { left: row.right - 62.0, top: row.top + 8.0, right: row.right - 38.0, bottom: row.top + 24.0 };
        context.outline_shape(&Shape::RoundedRect { bounds: tag, radius: 3.0 }, palette.stroke_strong)?;
        let letter = scene.catalog.text(copy::HISTORY_SECOND_MARK);
        context.draw_text(letter, TextStyle::Label, tag, palette.text_secondary, TextAlignment::Center)?;
    }
    let star = LogicalRect { left: row.right - 30.0, top: row.top + 2.0, right: row.right - 2.0, bottom: row.top + 30.0 };
    let mark = LogicalRect { left: star.left + 8.0, top: star.top + 9.0, right: star.left + 20.0, bottom: star.top + 19.0 };
    let mark_shape = Shape::Hexagon { bounds: mark, point_depth: 3.0, axis: ShapeAxis::Horizontal };
    if scene.facts.favourites.contains(&colour) {
        context.fill_shape(&mark_shape, Fill::Solid(palette.accent))?;
    } else {
        let ink = if scene.hover == Some(star_target) { palette.text_primary } else { palette.text_tertiary };
        context.stroke_shape(&mark_shape, 1.0, ink)?;
    }
    if scene.focus_visible && scene.focus == Some(row_target) {
        crate::ui::controls::draw_focus_ring(context, palette, scene.style, row, radius)?;
    }
    drawn.hits.push((star, star_target));
    drawn.hits.push((row, row_target));
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HEADER_HEIGHT, ROW_HEIGHT, list_height};

    #[test]
    fn the_height_counts_headers_rows_the_question_and_the_empty_line() {
        assert_eq!(list_height(0, 0, false), HEADER_HEIGHT + 36.0, "only the history's header and its empty line");
        assert_eq!(list_height(2, 10, false), 2.0 * HEADER_HEIGHT + 12.0 * ROW_HEIGHT);
        assert_eq!(list_height(0, 3, true), HEADER_HEIGHT + 20.0 + 3.0 * ROW_HEIGHT);
    }
}
