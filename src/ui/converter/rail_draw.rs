//! Drawing the rail: its column and edge, the search box with its clear
//! button, and the list under it with its scroll thumb. A row shows the kind
//! shown with the accent wash and its mark, or the console's pointed plate; a
//! hit of the search has the kind's name, or the unit's name over its kind's.
//! The rows of the Tools group wait for their pages and draw dimmed, with no
//! click. Each line that answers records where the list shows it.

// -- Crate Imports --
use super::compact::Metrics;
use super::rail::{Heading, Line, NAME_LEFT, NAME_WIDTH, RAIL_WIDTH, rail_column, wanted_line};
use super::rail_rows::rail_name;
use super::rail_search::Hit;
use super::window::{ConverterTarget, Drawn, SEARCH_LAYOUT, Scene};
use crate::config::BarStyle;
use crate::locale::TextKey;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle,
};
use crate::ui::controls::{FieldLayout, FieldLook, draw_focus_ring, draw_text_field_ending, field_text_box};
use crate::ui::copy::console_upper;
use crate::ui::glyphs::{glyph_edit::CLOSE, glyph_set::SEARCH};

const SEARCH_HINT: TextKey = TextKey::new("converter.rail.search");
const CATEGORIES: TextKey = TextKey::new("converter.rail.categories");
const UNITS: TextKey = TextKey::new("converter.rail.units");
const NO_MATCH: TextKey = TextKey::new("converter.rail.no_match");

/// A row's plate sits this far inside the column.
const PLATE_INSET: f32 = 4.0;
/// A header's text starts here; the console's bullet takes `BULLET_ROOM` more.
const HEADER_LEFT: f32 = 12.0;
const BULLET_ROOM: f32 = 14.0;
/// The search glyph's box and the room it takes before the text.
const SEARCH_GLYPH_LEFT: f32 = 10.0;
const SEARCH_GLYPH_SIDE: f32 = 16.0;
const SEARCH_LEAD: f32 = 22.0;
/// The clear button: a square at the box's right, and its glyph.
const CLEAR_SIDE: f32 = 18.0;
const CLEAR_RIGHT: f32 = 6.0;
const CLEAR_GLYPH: f32 = 10.0;
/// The room kept between the text and the clear button.
const CLEAR_GAP: f32 = 4.0;
/// The two lines of a unit hit: the unit's name and its kind's.
const HIT_NAME_TOP: f32 = 2.0;
const HIT_NAME_HEIGHT: f32 = 18.0;
const HIT_KIND_HEIGHT: f32 = 16.0;
/// The accent tick on a selected row.
const TICK_LEFT: f32 = 3.0;
const TICK_WIDTH: f32 = 3.0;
const TICK_HEIGHT: f32 = 14.0;
/// The empty result's words sit this far in and down.
const NO_MATCH_LEFT: f32 = 14.0;
const NO_MATCH_TOP: f32 = 10.0;
/// The scroll thumb, inset from the column's edge.
const THUMB_LEFT: f32 = 8.0;
const THUMB_RIGHT: f32 = 4.0;
const THUMB_MINIMUM: f32 = 32.0;

/// Draw the rail, recording what answers and where the list ended up.
pub(super) fn draw_rail(context: &mut RenderContext<'_>, scene: &Scene<'_>, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let rail = &scene.state.rail;
    let scale = context.dpi_scale();
    let column = rail_column(scene.size.height);
    context.fill_rect(column, palette.surface_raised)?;
    let edge = LogicalRect { left: scale.snap(RAIL_WIDTH) - scale.device_pixel(), right: scale.snap(RAIL_WIDTH), ..column };
    let divider = if scene.style == BarStyle::Premium { palette.stroke_subtle } else { palette.stroke_strong };
    context.fill_rect(edge, divider)?;
    let metrics = Metrics::of(scene.size.height);
    draw_search(context, scene, metrics.search, drawn)?;

    let list = LogicalRect { top: metrics.list_top, right: edge.left, ..column };
    let placed = rail.lines(metrics);
    let (scroll, limit) = rail.settled(&placed, wanted_line(rail, scene.state.model.category()), list.height());
    let scroll = scale.snap(scroll).clamp(0.0, limit);
    drawn.rail = (scroll, limit);
    context.with_clip(list, |context| {
        for shown in &placed {
            let bounds = LogicalRect { top: list.top + shown.top - scroll, bottom: list.top + shown.bottom - scroll, ..list };
            if bounds.bottom > list.top && bounds.top < list.bottom {
                draw_line(context, scene, shown.line, (bounds, list), drawn)?;
            }
        }
        Ok(())
    })?;
    let line = |top: f32| LogicalRect { top: scale.snap(top), bottom: scale.snap(top) + scale.device_pixel(), ..list };
    if scroll > 0.0 {
        context.fill_rect(line(list.top), palette.stroke_subtle)?;
    }
    if scroll < limit {
        context.fill_rect(line(list.bottom - scale.device_pixel()), palette.stroke_subtle)?;
    }
    if limit > 0.0 {
        let length = (list.height() * list.height() / (list.height() + limit)).max(THUMB_MINIMUM);
        let top = list.top + (list.height() - length) * (scroll / limit);
        let thumb = LogicalRect { left: RAIL_WIDTH - THUMB_LEFT, top, right: RAIL_WIDTH - THUMB_RIGHT, bottom: top + length };
        context.fill_shape(&Shape::RoundedRect { bounds: thumb, radius: 2.0 }, Fill::Solid(palette.stroke_strong))?;
    }
    Ok(())
}

/// The search box at `field`: a glyph, the text or its hint, and a clear
/// button while there is text. The box answers under the button.
fn draw_search(context: &mut RenderContext<'_>, scene: &Scene<'_>, field: LogicalRect, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let search = &scene.state.rail.search;
    let focused = scene.focus == Some(ConverterTarget::Search);
    let look = FieldLook {
        text: search.field().text(),
        placeholder: scene.catalog.text(SEARCH_HINT),
        editing: focused.then_some(search.field()),
        refused: false,
        disabled: false,
        lead: SEARCH_LEAD,
        scroll: if focused { scene.scroll } else { 0.0 },
    };
    let middle = (field.top + field.bottom) / 2.0;
    let button = LogicalRect {
        left: field.right - CLEAR_RIGHT - CLEAR_SIDE,
        top: middle - CLEAR_SIDE / 2.0,
        right: field.right - CLEAR_RIGHT,
        bottom: middle + CLEAR_SIDE / 2.0,
    };
    // The text and its caret end before the clear button.
    let text_right = if search.is_active() { button.left - CLEAR_GAP } else { field_text_box(field, SEARCH_LEAD).right };
    match draw_text_field_ending(context, palette, scene.style, field, text_right, &look)? {
        Some(shown) => {
            drawn.layouts[SEARCH_LAYOUT] = Some(shown.layout.clone());
            drawn.caret = Some(shown);
        }
        None => {
            let inner = LogicalRect { right: text_right, ..field_text_box(field, SEARCH_LEAD) };
            let stops = context.caret_stops(search.field().text(), TextStyle::Body);
            drawn.layouts[SEARCH_LAYOUT] = Some(FieldLayout::new(inner, inner.left, &stops));
        }
    }
    let left = field.left + SEARCH_GLYPH_LEFT;
    let glyph = LogicalRect { left, top: middle - SEARCH_GLYPH_SIDE / 2.0, right: left + SEARCH_GLYPH_SIDE, bottom: middle + SEARCH_GLYPH_SIDE / 2.0 };
    context.stroke_glyph(&SEARCH, glyph, palette.text_secondary, scene.finish())?;
    if search.is_active() {
        let target = ConverterTarget::SearchClear;
        let (hovered, pressed) = scene.is_hot(target);
        if hovered || pressed {
            context.fill_shape(&scene.shape(button), Fill::Solid(palette.surface_pressed))?;
        }
        let ink = if hovered || pressed { palette.text_primary } else { palette.text_secondary };
        let mark = LogicalRect {
            left: (button.left + button.right - CLEAR_GLYPH) / 2.0,
            top: middle - CLEAR_GLYPH / 2.0,
            right: (button.left + button.right + CLEAR_GLYPH) / 2.0,
            bottom: middle + CLEAR_GLYPH / 2.0,
        };
        context.stroke_glyph(&CLOSE, mark, ink, scene.finish())?;
        drawn.hits.push((button, target));
    }
    drawn.hits.push((field, ConverterTarget::Search));
    Ok(())
}

/// One line of the list at `bounds`, answering where `list` shows it.
fn draw_line(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    line: Line,
    (bounds, list): (LogicalRect, LogicalRect),
    drawn: &mut Drawn,
) -> Result<(), RenderError> {
    let palette = scene.palette;
    let rail = &scene.state.rail;
    let answers = |target: ConverterTarget, drawn: &mut Drawn| {
        let shown = LogicalRect { top: bounds.top.max(list.top), bottom: bounds.bottom.min(list.bottom), ..bounds };
        drawn.hits.push((shown, target));
    };
    match line {
        Line::Header(heading) => draw_header(context, scene, heading, bounds),
        Line::Category(category) => {
            let target = ConverterTarget::Category(category);
            let selected = scene.state.model.category() == category;
            let name = rail_name(category, scene.catalog);
            draw_row(context, scene, bounds, target, selected, |context, ink| draw_name(context, name, bounds, ink))?;
            answers(target, drawn);
            Ok(())
        }
        Line::Tool(tool) => {
            let name = scene.catalog.text(tool.name());
            draw_name(context, name, bounds, palette.text_disabled)
        }
        Line::Hit(at) => {
            let target = ConverterTarget::Hit(at);
            let selected = at == rail.search.highlighted();
            match rail.search.hits()[at] {
                Hit::Category(category) => {
                    let name = rail_name(category, scene.catalog);
                    draw_row(context, scene, bounds, target, selected, |context, ink| draw_name(context, name, bounds, ink))?;
                }
                Hit::Unit(unit) => {
                    let name = capitalised(scene.catalog.text(unit.name()));
                    let kind = rail_name(unit.category(), scene.catalog);
                    draw_row(context, scene, bounds, target, selected, |context, ink| {
                        let first = LogicalRect { top: bounds.top + HIT_NAME_TOP, bottom: bounds.top + HIT_NAME_TOP + HIT_NAME_HEIGHT, ..text_box(bounds) };
                        context.draw_text(&name, TextStyle::Body, first, ink, TextAlignment::Leading)?;
                        let second = LogicalRect { top: first.bottom, bottom: first.bottom + HIT_KIND_HEIGHT, ..first };
                        let quiet = if selected { palette.text_secondary } else { palette.text_tertiary };
                        context.draw_text(kind, TextStyle::Caption, second, quiet, TextAlignment::Leading)
                    })?;
                }
            }
            answers(target, drawn);
            Ok(())
        }
        Line::NoMatch => {
            let words = LogicalRect { left: NO_MATCH_LEFT, top: bounds.top + NO_MATCH_TOP, bottom: bounds.top + NO_MATCH_TOP + HIT_KIND_HEIGHT, ..bounds };
            context.draw_text(scene.catalog.text(NO_MATCH), TextStyle::Caption, words, palette.text_tertiary, TextAlignment::Leading)
        }
    }
}

/// A row's plate and mark when it is the one shown or under the pointer, its
/// focus ring while the rail has the keyboard, and what it says in `ink`.
fn draw_row(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    bounds: LogicalRect,
    target: ConverterTarget,
    selected: bool,
    say: impl FnOnce(&mut RenderContext<'_>, Color) -> Result<(), RenderError>,
) -> Result<(), RenderError> {
    let palette = scene.palette;
    let plate = LogicalRect { left: PLATE_INSET, right: RAIL_WIDTH - PLATE_INSET, ..bounds };
    let middle = (plate.top + plate.bottom) / 2.0;
    let (hovered, pressed) = scene.is_hot(target);
    if selected {
        let wash = if pressed { palette.accent_wash_strong } else { palette.accent_wash };
        match scene.style {
            BarStyle::Premium => {
                context.fill_shape(&Shape::RoundedRect { bounds: plate, radius: scene.radius() }, Fill::Solid(wash))?;
                let tick = LogicalRect { left: plate.left + TICK_LEFT, top: middle - TICK_HEIGHT / 2.0, right: plate.left + TICK_LEFT + TICK_WIDTH, bottom: middle + TICK_HEIGHT / 2.0 };
                context.fill_shape(&Shape::RoundedRect { bounds: tick, radius: TICK_WIDTH / 2.0 }, Fill::Solid(palette.accent))?;
            }
            BarStyle::Console => {
                let pointed = Shape::LeadingPoint { bounds: plate, point_depth: 12.0 };
                context.fill_shape(&pointed, Fill::Solid(wash))?;
                context.outline_shape(&pointed, palette.accent)?;
            }
        }
    } else if hovered || pressed {
        context.fill_shape(&scene.shape(plate), Fill::Solid(palette.surface_control))?;
    }
    let ink = if selected || hovered || pressed { palette.text_primary } else { palette.text_secondary };
    say(context, ink)?;
    if selected && scene.focus == Some(ConverterTarget::Rail) && scene.focus_visible {
        draw_focus_ring(context, palette, scene.style, plate, scene.radius())?;
    }
    Ok(())
}

/// A kind's name, in the row's one line.
fn draw_name(context: &mut RenderContext<'_>, name: &str, bounds: LogicalRect, ink: Color) -> Result<(), RenderError> {
    context.draw_text(name, TextStyle::Body, text_box(bounds), ink, TextAlignment::Leading)
}

/// Where a row's words sit.
fn text_box(bounds: LogicalRect) -> LogicalRect {
    LogicalRect { left: NAME_LEFT, right: NAME_LEFT + NAME_WIDTH, ..bounds }
}

/// A group's header: its words in the label style, with the console's hexagon
/// bullet and capitals.
fn draw_header(context: &mut RenderContext<'_>, scene: &Scene<'_>, heading: Heading, bounds: LogicalRect) -> Result<(), RenderError> {
    let palette = scene.palette;
    let key = match heading {
        Heading::Group(group) => group.name(),
        Heading::Categories => CATEGORIES,
        Heading::Units => UNITS,
    };
    let middle = (bounds.top + bounds.bottom) / 2.0;
    let mut left = HEADER_LEFT;
    let words = match scene.style {
        BarStyle::Premium => scene.catalog.text(key).to_owned(),
        BarStyle::Console => {
            let bullet = Shape::Hexagon {
                bounds: LogicalRect { left, top: middle - 3.5, right: left + 8.0, bottom: middle + 3.5 },
                point_depth: 2.0,
                axis: ShapeAxis::Horizontal,
            };
            context.outline_shape(&bullet, palette.text_tertiary)?;
            left += BULLET_ROOM;
            console_upper(scene.catalog.text(key))
        }
    };
    let text = LogicalRect { left, right: NAME_LEFT + NAME_WIDTH, ..bounds };
    context.draw_text(&words, TextStyle::Label, text, palette.text_tertiary, TextAlignment::Leading)
}

/// `name` with its first letter in capitals, as a hit's first line shows a
/// unit's name.
fn capitalised(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}
