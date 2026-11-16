//! Drawing the Colours view's list: a header for the favourites and one for
//! the colours picked, then a row of 32 for each colour, as the colour
//! history window draws it. A row is a hexagon swatch and the colour in the
//! copy format; the colour shown wears the accent wash and a bar at its left,
//! the colour it is set against a B, and the hexagon at the row's end is the
//! star, filled with the accent while the colour is starred. A copy says
//! "Copied", or "Not copied", in the value's place.

// -- Crate Imports --
use super::WindowTarget;
use super::colours::{ColourGroup, ROW};
use super::draw::{Drawn, HEADER_GAP, HEADER_LEFT, Scene, SELECTED_BAR};
use super::layout::{HEADER, rect};
use super::state_colours::colour_of;
use crate::config::{BarStyle, HexColour};
use crate::render::theme::Rgb8;
use crate::render::{Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle};
use crate::ui::RowAct;
use crate::ui::controls::{control_plate, draw_focus_ring};
use crate::ui::copy::{HISTORY_COPIED, HISTORY_NOT_COPIED, console_upper};
use crate::ui::settings_copy::{HISTORY_FAVOURITES, HISTORY_HISTORY, HISTORY_SECOND_MARK};

/// The room between the list's sides and a row's plate.
pub(super) const INSET: f32 = 6.0;
/// Where a row's value starts from its plate's left.
pub(super) const VALUE_LEFT: f32 = 32.0;
/// A colour whose channels add up to less than this has its hexagon outlined.
const DARK: u32 = 60;
/// The star's cell at the row's end, and its hexagon.
pub(super) const STAR_CELL: f32 = 24.0;
const STAR_SIDE: f32 = 12.0;
const STAR_DEPTH: f32 = 3.0;
/// The B tag's width and height.
pub(super) const TAG: (f32, f32) = (20.0, 16.0);

/// A colour as a drawing colour.
pub(super) fn paint(colour: HexColour) -> Color {
    Rgb8::new(colour.red, colour.green, colour.blue).to_color()
}

/// A group's header at `top`: its name and a rule to the list's right edge.
pub(super) fn draw_colour_header(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    (list, top): (LogicalRect, f32),
    place: usize,
) -> Result<(), RenderError> {
    let state = scene.state;
    let Some(item) = state.section(place).and_then(|section| section.items.first()).and_then(|first| state.item(*first)) else {
        return Ok(());
    };
    let key = match ColourGroup::of(item.kind) {
        ColourGroup::Favourites => HISTORY_FAVOURITES,
        ColourGroup::History => HISTORY_HISTORY,
    };
    let words = match scene.style {
        BarStyle::Premium => scene.catalog.text(key).to_owned(),
        BarStyle::Console => console_upper(scene.catalog.text(key)),
    };
    let width = context.measure_text(&words, TextStyle::Label).width.ceil();
    let label = rect(list.left + HEADER_LEFT, top, list.left + HEADER_LEFT + width, top + HEADER);
    context.draw_text(&words, TextStyle::Label, label, scene.palette.text_secondary, TextAlignment::Leading)?;
    let scale = context.dpi_scale();
    let line = scale.snap(top + HEADER / 2.0);
    let rule = rect(label.right + HEADER_GAP, line, list.right - HEADER_LEFT, line + scale.device_pixel());
    if rule.width() > 0.0 {
        context.fill_rect(rule, scene.palette.stroke_subtle)?;
    }
    Ok(())
}

/// The colour row of the entry at `place`, at `top` in `list`.
pub(super) fn draw_colour_row(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    (list, top): (LogicalRect, f32),
    place: usize,
    drawn: &mut Drawn,
) -> Result<(), RenderError> {
    let (state, palette) = (scene.state, scene.palette);
    let Some((item, colour)) = state.item(place).and_then(|item| Some((item, colour_of(item)?))) else {
        return Ok(());
    };
    let key = item.row.key;
    drawn.on_screen.push(key);
    let row = rect(list.left + INSET, top, list.right - INSET, top + ROW);
    let star_act = item.row.actions.iter().map(|action| action.act).find(|act| matches!(act, RowAct::Star { .. }));
    let star_target = star_act.map(|act| WindowTarget::Action(key, act));
    let pointed = scene.hover == Some(WindowTarget::Row(key)) || (star_target.is_some() && scene.hover == star_target);
    let ring = scene.focus == Some(WindowTarget::List) && scene.focus_visible && state.cursor() == Some(key);
    if state.shown_key() == Some(key) || state.is_selected(key) {
        context.fill_shape(&control_plate(scene.style, row, 6.0), Fill::Solid(palette.accent_wash))?;
        let bar_top = row.top + (ROW - SELECTED_BAR) / 2.0;
        context.fill_rect(rect(row.left, bar_top, row.left + 3.0, bar_top + SELECTED_BAR), palette.accent)?;
    } else if pointed || ring {
        context.fill_shape(&control_plate(scene.style, row, 6.0), Fill::Solid(palette.surface_control))?;
    }
    let swatch = rect(row.left + 8.0, row.top + 7.5, row.left + 28.0, row.top + 24.5);
    let hexagon = Shape::Hexagon { bounds: swatch, point_depth: 5.0, axis: ShapeAxis::Horizontal };
    context.fill_shape(&hexagon, Fill::Solid(paint(colour)))?;
    if u32::from(colour.red) + u32::from(colour.green) + u32::from(colour.blue) < DARK {
        context.outline_shape(&hexagon, palette.stroke_strong)?;
    }
    let star = rect(row.right - STAR_CELL, row.top + 2.0, row.right, row.bottom - 2.0);
    let against = state.against_key() == Some(key);
    let value = rect(row.left + VALUE_LEFT, row.top, star.left - if against { TAG.0 + 4.0 } else { 2.0 }, row.bottom);
    let copied = state.copied_for(key, scene.now);
    match copied {
        Some(failed) => {
            let (words, ink) = if failed { (HISTORY_NOT_COPIED, palette.status_critical) } else { (HISTORY_COPIED, palette.text_secondary) };
            context.draw_text(scene.catalog.text(words), TextStyle::Body, value, ink, TextAlignment::Leading)?;
        }
        None => {
            context.draw_text(&item.row.title, TextStyle::Body, value, palette.text_primary, TextAlignment::Leading)?;
            if against {
                draw_second_mark(context, scene, rect(star.left - TAG.0 - 2.0, row.top + (ROW - TAG.1) / 2.0, star.left - 2.0, row.top + (ROW + TAG.1) / 2.0))?;
            }
        }
    }
    let shown = |bounds: LogicalRect| LogicalRect { top: bounds.top.max(list.top), bottom: bounds.bottom.min(list.bottom), ..bounds };
    // A row that says how its copy went shows no star, as every row does not.
    if let (Some(act), Some(target), None) = (star_act, star_target, copied) {
        draw_star(context, scene, (star, target), matches!(act, RowAct::Star { on: true }))?;
        drawn.hits.push((shown(star), target));
    }
    if ring {
        draw_focus_ring(context, palette, scene.style, row, 6.0)?;
    }
    drawn.hits.push((shown(row), WindowTarget::Row(key)));
    Ok(())
}

/// The small outlined B on the colour the shown one is set against.
fn draw_second_mark(context: &mut RenderContext<'_>, scene: &Scene<'_>, tag: LogicalRect) -> Result<(), RenderError> {
    let radius = if scene.style == BarStyle::Premium { 3.0 } else { 0.0 };
    context.outline_shape(&Shape::RoundedRect { bounds: tag, radius }, scene.palette.stroke_strong)?;
    let letter = scene.catalog.text(HISTORY_SECOND_MARK);
    context.draw_text(letter, TextStyle::Label, tag, scene.palette.text_secondary, TextAlignment::Center)
}

/// A hexagon in the star's cell: filled with the accent while starred.
fn draw_star(context: &mut RenderContext<'_>, scene: &Scene<'_>, (cell, target): (LogicalRect, WindowTarget), starred: bool) -> Result<(), RenderError> {
    let palette = scene.palette;
    let (left, top) = (cell.left + (cell.width() - STAR_SIDE) / 2.0, cell.top + (cell.height() - STAR_SIDE + 2.0) / 2.0);
    let mark = Shape::Hexagon { bounds: rect(left, top, left + STAR_SIDE, top + STAR_SIDE - 2.0), point_depth: STAR_DEPTH, axis: ShapeAxis::Horizontal };
    if starred {
        return context.fill_shape(&mark, Fill::Solid(palette.accent));
    }
    let ink = if scene.hover == Some(target) { palette.text_primary } else { palette.text_tertiary };
    context.stroke_shape(&mark, 1.0, ink)
}
