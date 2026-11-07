//! Drawing the rail: its column and edge, the search box (`rail_search_draw`)
//! and the list under it with its scroll thumb. A row shows the kind
//! shown with the accent wash and its mark, or the console's pointed plate,
//! whether it is a kind or a page of the Tools group; a hit of the search has
//! the page's name, or the unit's name over its kind's. Each line that answers
//! records where the list shows it.

// -- Crate Imports --
use super::compact::Metrics;
use super::page::{CONVERTER_MINIMUM_SIZE, rail_width};
use super::rail::{Heading, Line, NAME_LEFT, name_width, rail_column, wanted_line};
use super::rail_rows::{RailRow, rail_name, short_name};
use super::rail_search::Hit;
use super::rail_search_draw::draw_search;
use super::window::{ConverterTarget, Drawn, Scene};
use crate::config::BarStyle;
use crate::locale::{Catalog, TextKey};
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle,
};
use crate::ui::controls::draw_focus_ring;
use crate::ui::copy::console_upper;
use crate::ui::start::converter_core::CategoryRef;

const CATEGORIES: TextKey = TextKey::new("converter.rail.categories");
const UNITS: TextKey = TextKey::new("converter.rail.units");
const NO_MATCH: TextKey = TextKey::new("converter.rail.no_match");

/// A row's plate sits this far inside the column.
const PLATE_INSET: f32 = 4.0;
/// The search box ends this far from the column's right edge.
const SEARCH_INSET: f32 = 8.0;
/// How much more room than the minimum rail's a full name needs, and the
/// room it leaves over its measured width.
const FULL_NAME_MARGIN: f32 = 8.0;
const FULL_NAME_SPARE: f32 = 2.0;
/// A header's text starts here; the console's bullet takes `BULLET_ROOM` more.
const HEADER_LEFT: f32 = 12.0;
const BULLET_ROOM: f32 = 14.0;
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
    let column = rail_column(scene.size);
    context.fill_rect(column, palette.surface_raised)?;
    let edge = LogicalRect { left: scale.snap(column.right) - scale.device_pixel(), right: scale.snap(column.right), ..column };
    let divider = if scene.style == BarStyle::Premium { palette.stroke_subtle } else { palette.stroke_strong };
    context.fill_rect(edge, divider)?;
    let metrics = Metrics::of(scene.size.height);
    draw_search(context, scene, LogicalRect { right: column.right - SEARCH_INSET, ..metrics.search }, drawn)?;

    let list = LogicalRect { top: metrics.list_top, right: edge.left, ..column };
    let placed = rail.lines(metrics);
    let (scroll, limit) = rail.settled(&placed, wanted_line(rail, scene.state.place()), list.height());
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
        let thumb = LogicalRect { left: column.right - THUMB_LEFT, top, right: column.right - THUMB_RIGHT, bottom: top + length };
        context.fill_shape(&Shape::RoundedRect { bounds: thumb, radius: 2.0 }, Fill::Solid(palette.stroke_strong))?;
    }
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
    let text = text_box(scene, bounds);
    let answers = |target: ConverterTarget, drawn: &mut Drawn| {
        let shown = LogicalRect { top: bounds.top.max(list.top), bottom: bounds.bottom.min(list.bottom), ..bounds };
        drawn.hits.push((shown, target));
    };
    match line {
        Line::Header(heading) => draw_header(context, scene, heading, bounds),
        Line::Category(category) => {
            let target = ConverterTarget::Category(category);
            let selected = scene.state.place() == RailRow::Category(category);
            let name = fitted_name(context, scene.catalog, category, text.width());
            draw_row(context, scene, bounds, target, selected, |context, ink| draw_name(context, name, text, ink))?;
            answers(target, drawn);
            Ok(())
        }
        Line::Tool(tool) => {
            let target = ConverterTarget::Tool(tool);
            let selected = scene.state.place() == RailRow::Tool(tool);
            let name = scene.catalog.text(tool.name());
            draw_row(context, scene, bounds, target, selected, |context, ink| draw_name(context, name, text, ink))?;
            answers(target, drawn);
            Ok(())
        }
        Line::Hit(at) => {
            let target = ConverterTarget::Hit(at);
            let selected = at == rail.search.highlighted();
            match rail.search.hits()[at] {
                Hit::Category(category) => {
                    let name = fitted_name(context, scene.catalog, category, text.width());
                    draw_row(context, scene, bounds, target, selected, |context, ink| draw_name(context, name, text, ink))?;
                }
                Hit::Tool(tool) => {
                    let name = scene.catalog.text(tool.name());
                    draw_row(context, scene, bounds, target, selected, |context, ink| draw_name(context, name, text, ink))?;
                }
                Hit::Unit(unit) => {
                    let name = capitalised(scene.catalog.text(unit.name()));
                    let kind = rail_name(unit.category(), scene.catalog);
                    draw_row(context, scene, bounds, target, selected, |context, ink| {
                        let first = LogicalRect { top: bounds.top + HIT_NAME_TOP, bottom: bounds.top + HIT_NAME_TOP + HIT_NAME_HEIGHT, ..text };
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
    let plate = LogicalRect { left: PLATE_INSET, right: rail_column(scene.size).right - PLATE_INSET, ..bounds };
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

/// A kind's name in `text`, the row's one line.
fn draw_name(context: &mut RenderContext<'_>, name: &str, text: LogicalRect, ink: Color) -> Result<(), RenderError> {
    context.draw_text(name, TextStyle::Body, text, ink, TextAlignment::Leading)
}

/// Where a row's words sit.
fn text_box(scene: &Scene<'_>, bounds: LogicalRect) -> LogicalRect {
    LogicalRect { left: NAME_LEFT, right: NAME_LEFT + name_width(rail_column(scene.size).right), ..bounds }
}

/// The name a kind shows in a row with `room` for its words: its own catalog
/// name when it fits, else the short one a kind with a long name has.
fn fitted_name<'a>(context: &RenderContext<'_>, catalog: &'a Catalog, category: CategoryRef, room: f32) -> &'a str {
    let full = catalog.text(category.name());
    if short_name(category).is_none() || shows_full_name(context.measure_text(full, TextStyle::Body).width, room) {
        return full;
    }
    rail_name(category, catalog)
}

/// Whether a name `measured` wide shows in full in a row with `room` for it,
/// rather than the short one. Never in the rail of the minimum width or one
/// within `FULL_NAME_MARGIN` of it, whatever a font measures, so the minimum
/// keeps its look; elsewhere when it fits with `FULL_NAME_SPARE` to spare.
fn shows_full_name(measured: f32, room: f32) -> bool {
    room >= name_width(rail_width(CONVERTER_MINIMUM_SIZE.width)) + FULL_NAME_MARGIN && measured <= room - FULL_NAME_SPARE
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
    let text = LogicalRect { left, right: NAME_LEFT + name_width(rail_column(scene.size).right), ..bounds };
    context.draw_text(&words, TextStyle::Label, text, palette.text_tertiary, TextAlignment::Leading)
}

/// `name` with its first letter in capitals, as a hit's first line shows a
/// unit's name.
fn capitalised(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SEARCH_INSET, fitted_name, shows_full_name};
    use crate::locale::Catalog;
    use crate::render::{LogicalSize, RenderDevice, TextStyle};
    use crate::ui::converter::page::rail_width;
    use crate::ui::converter::rail::{name_width, rail_column};
    use crate::ui::converter::rail_rows::{listed_categories, rail_name, short_name};

    #[test]
    fn a_full_name_shows_only_beyond_the_minimum_rail_and_when_it_fits_with_room_to_spare() {
        let minimum = name_width(rail_width(560.0));
        assert_eq!(minimum, 124.0);
        assert!(!shows_full_name(10.0, minimum), "the minimum keeps the short names whatever a font measures");
        assert!(!shows_full_name(10.0, minimum + 7.0), "and so does a rail just wider");
        assert!(shows_full_name(100.0, minimum + 8.0), "a rail 8 wider can show them");
        assert!(shows_full_name(170.0, 172.0), "2 to spare");
        assert!(!shows_full_name(171.0, 172.0), "less than 2 to spare");
        assert!(!shows_full_name(300.0, 172.0));
    }

    #[test]
    fn the_search_box_and_the_names_follow_the_rail_column() {
        let minimum = rail_column(LogicalSize { width: 560.0, height: 400.0 });
        assert_eq!(minimum.right - SEARCH_INSET, 144.0, "the search box ends where it always did");
        assert_eq!(rail_column(LogicalSize { width: 680.0, height: 460.0 }).right - SEARCH_INSET, 192.0);
    }

    #[test]
    fn a_kind_with_a_long_name_shows_the_short_one_at_the_minimum_and_its_own_in_a_wide_rail() {
        let device = RenderDevice::new().expect("a render device");
        device
            .draw_pixels(200, 40, |context| {
                for tag in ["en", "fr"] {
                    let catalog = Catalog::bundled(tag).expect("bundled");
                    let (narrow, wide) = (name_width(rail_width(560.0)), name_width(rail_width(1000.0)));
                    let long: Vec<_> = listed_categories().into_iter().filter(|category| short_name(*category).is_some()).collect();
                    assert!(long.len() >= 2, "{tag}: the kinds with a short name");
                    for category in long {
                        let short = rail_name(category, catalog);
                        assert_eq!(fitted_name(context, catalog, category, narrow), short, "{tag}: the minimum shows {short}");
                        let full = catalog.text(category.name());
                        assert!(context.measure_text(full, TextStyle::Body).width <= wide - 2.0, "{tag}: {full} fits the widest rail");
                        assert_eq!(fitted_name(context, catalog, category, wide), full, "{tag}: a wide rail shows {full}");
                    }
                }
                Ok(())
            })
            .expect("measured");
    }
}
