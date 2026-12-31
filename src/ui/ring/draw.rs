//! Drawing a ring into its window: under a second ring the way back to the
//! first, then the shadow, a plate and its item per slot with what the keys
//! show on it, the hub with the mark of the aim and its words, and the tip.

// -- Crate Imports --
use super::keys::draw_number;
use super::layout::{Content, content};
use super::marks::{RingMarks, draw_add_here};
use super::plate::{PlateState, cell_shape, draw_cell, draw_focus, draw_hub, faded, hub_shape};
use super::name_fit::draw_name;
use super::signposts::{PLATE_NAME_SIZE, draw_spoke, is_cut, words_box};
use super::tip::draw_tip;
use super::trail::draw_way_back;
use super::words;
use super::{RingFace, RingIcon, RingStage, RingView};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::{LogoInks, Palette};
use crate::render::{
    Color, Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, OwnedPath, PathCap,
    PathFinish, PathJoin, RenderContext, Shadow, Shape, TextAlignment, TextStyle,
};
use crate::ring::{Aim, Cell, Point};
use crate::ui::glyphs::draw_module_logo;
use crate::ui::glyphs::glyph_edit::{CHEVRON_RIGHT, CLOSE};
use crate::ui::start::icon_key;

/// How much of a cell is left while another one runs.
const PASSED_OVER: f32 = 0.15;
/// How much of an unavailable item's icon is left.
const UNAVAILABLE: f32 = 0.45;
/// How much of a cell is left where its item was carried off.
const MOVING: f32 = 0.3;

/// What a slot's plate shows under `view`.
pub(super) fn state_of(view: &RingView<'_>, index: usize) -> PlateState {
    let aimed = view.aim == Some(Aim::Slot(index));
    match view.faces.get(index).and_then(Option::as_ref) {
        None => PlateState::Empty,
        Some(face) if face.why.is_some() => PlateState::Off { aimed },
        Some(_) if aimed => PlateState::Lit,
        Some(_) => PlateState::Rest,
    }
}

/// The slot the aim is on.
fn aimed(view: &RingView<'_>) -> Option<usize> {
    match view.aim {
        Some(Aim::Slot(index)) => Some(index),
        Some(Aim::Hub) | None => None,
    }
}

/// The item named under the ring and its cell: the aimed one, or the focused
/// one.
pub(super) fn named<'a>(view: &RingView<'a>) -> Option<(&'a RingFace, &'a Cell)> {
    let index = aimed(view).or(view.focus)?;
    Some((view.faces.get(index)?.as_ref()?, view.layout.cells.get(index)?))
}

/// The style of the name on `cell`, and where its lines start.
fn name_style(cell: &Cell) -> (TextStyle, TextAlignment) {
    match cell.spoke {
        None => (TextStyle::Caption, TextAlignment::Center),
        Some(_) => (TextStyle::PlateName, TextAlignment::Leading),
    }
}

fn boxes_of(context: &RenderContext<'_>, face: &RingFace, stage: &RingStage, cell: &Cell) -> Content {
    content(&|text| context.measure_text(text, name_style(cell).0).width, face, stage, cell)
}

/// Whether an item needs its tip: always on a comb cell, and on a signpost only
/// when its plate cuts what it says.
pub(super) fn wants_tip(context: &RenderContext<'_>, face: &RingFace, stage: &RingStage, cell: &Cell) -> bool {
    let name = |text: &str| context.measure_text(text, TextStyle::PlateName).width;
    let why = |text: &str| context.measure_text(text, TextStyle::Readout).width;
    let boxes = boxes_of(context, face, stage, cell);
    let shrunk = boxes.name_size / PLATE_NAME_SIZE;
    cell.spoke.is_none() || is_cut(&|text| name(text) * shrunk, &why, &boxes)
}

pub(crate) fn draw_ring(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    catalog: &Catalog,
    view: &RingView<'_>,
    stage: RingStage,
) -> Result<(), RenderError> {
    draw_marked_ring(context, palette, style, catalog, view, (stage, None))
}

/// The ring, or with `marks` the ring being changed: each free slot says it
/// takes an item, the slots marked are outlined, and no tip shows.
pub(crate) fn draw_marked_ring(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    catalog: &Catalog,
    view: &RingView<'_>,
    (stage, marks): (RingStage, Option<&RingMarks<'_>>),
) -> Result<(), RenderError> {
    let alpha = |index: usize| match view.only {
        Some(only) if only != index => PASSED_OVER,
        _ if marks.is_some_and(|marks| marks.moving == Some(index)) => MOVING,
        _ => 1.0,
    };
    if let Some(first) = view.first {
        draw_way_back(context, palette, style, &stage, first)?;
    }
    if style == BarStyle::Premium {
        let standing = view.layout.cells.iter().enumerate().filter(|&(index, _)| alpha(index) == 1.0);
        let mut shapes: Vec<Shape> =
            standing.map(|(_, cell)| cell_shape(style, &stage, cell)).collect();
        shapes.push(hub_shape(style, &stage));
        context.draw_shadow(
            &shapes,
            Shadow { offset: LogicalPoint { x: 0.0, y: 8.0 }, blur: 14.0, color: palette.shadow_key },
        )?;
    }
    for (index, cell) in view.layout.cells.iter().enumerate() {
        let state = state_of(view, index);
        draw_spoke(context, palette, &stage, cell, state, alpha(index))?;
        draw_cell(context, palette, style, (&stage, cell), state, alpha(index))?;
        match view.faces.get(index).and_then(Option::as_ref) {
            Some(face) => draw_item(context, palette, style, (face, state), &stage, cell, alpha(index))?,
            None if let Some(marks) = marks => draw_add_here(context, palette, style, (&stage, cell), marks.add_here)?,
            None => {
                let area = stage.rect(cell.content);
                let area = if cell.spoke.is_some() { words_box(area, false, false) } else { area };
                let ink = faded(palette.text_secondary, alpha(index));
                context.draw_text(words::empty(catalog), TextStyle::Readout, area, ink, name_style(cell).1)?;
            }
        }
        if let Some(marks) = marks {
            marks.draw(context, palette, style, (&stage, cell), index)?;
        }
        if view.focus == Some(index) {
            draw_focus(context, palette, style, (&stage, cell))?;
        }
        if view.numbers && state != PlateState::Empty {
            draw_number(context, palette, style, &stage, (cell, index))?;
        }
    }
    let cancel = view.aim == Some(Aim::Hub);
    draw_hub(context, palette, style, &stage, cancel)?;
    if let Some(index) = aimed(view)
        && let Some(cell) = view.layout.cells.get(index)
        && state_of(view, index) != PlateState::Empty
    {
        draw_aim_mark(context, palette, &stage, cell.angle)?;
    }
    draw_hub_words(context, palette, style, catalog, view, &stage, cancel)?;
    if let Some((face, cell)) = named(view)
        && view.only.is_none()
        && marks.is_none()
        && wants_tip(context, face, &stage, cell)
    {
        draw_tip(context, palette, style, &stage, (view.layout, view.first), &words::tip_line(face, catalog))?;
    }
    Ok(())
}

fn finish(style: BarStyle) -> GlyphFinish {
    match style {
        BarStyle::Premium => GlyphFinish::Round,
        BarStyle::Console => GlyphFinish::Square,
    }
}

pub(super) fn draw_item(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    (face, state): (&RingFace, PlateState),
    stage: &RingStage,
    cell: &Cell,
    alpha: f32,
) -> Result<(), RenderError> {
    let ink = faded(
        match state {
            PlateState::Lit => palette.on_accent,
            PlateState::Off { .. } | PlateState::Empty => palette.text_secondary,
            PlateState::Rest => palette.text_primary,
        },
        alpha,
    );
    let why_ink = match state {
        PlateState::Lit => ink,
        _ => faded(palette.text_secondary, alpha),
    };
    let (name_style, alignment) = name_style(cell);
    let boxes = boxes_of(context, face, stage, cell);
    let icon_alpha = match state {
        PlateState::Off { .. } => alpha * UNAVAILABLE,
        _ => alpha,
    };
    match &face.icon {
        // Brand inks would be lost on the accent: a lit logo takes the text's.
        RingIcon::Logo(logo) if state == PlateState::Lit => {
            let inks = LogoInks { brackets: ink, bar: ink, motif: ink, petal_near: ink, petal_far: ink };
            draw_module_logo(context, boxes.icon, *logo, &inks, icon_alpha / alpha)?;
        }
        _ => draw_icon(context, palette, style, face, boxes.icon, (faded(ink, icon_alpha / alpha), icon_alpha))?,
    }
    draw_name(context, &boxes, (name_style, alignment), ink)?;
    if let Some((why, bounds)) = &boxes.why {
        context.draw_text(why, TextStyle::Readout, *bounds, why_ink, alignment)?;
    }
    if face.opens {
        context.stroke_glyph(&CHEVRON_RIGHT, boxes.chevron, ink, finish(style))?;
    }
    Ok(())
}

/// The icon of `face` in `bounds`: its glyph in `ink`, or its picture at
/// `alpha`, the name's initial while the device does not hold it.
pub(crate) fn draw_icon(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    face: &RingFace,
    bounds: LogicalRect,
    (ink, alpha): (Color, f32),
) -> Result<(), RenderError> {
    match &face.icon {
        RingIcon::Glyph(glyph) => context.stroke_glyph(glyph, bounds, ink, finish(style)),
        RingIcon::Logo(logo) => draw_module_logo(context, bounds, *logo, &palette.logo, alpha),
        RingIcon::Picture(of) => {
            let pixels = context.dpi_scale().logical_to_physical(bounds.width()).max(1) as u32;
            if context.draw_image(icon_key(of, pixels), bounds, alpha)? {
                return Ok(());
            }
            draw_initial(context, palette, style, &face.name, bounds, alpha)
        }
    }
}

/// The name's first letter on a small plate, for an icon not held.
fn draw_initial(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    name: &str,
    bounds: LogicalRect,
    alpha: f32,
) -> Result<(), RenderError> {
    let plate = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius: 5.0 },
        BarStyle::Console => Shape::Rect(bounds),
    };
    context.fill_shape(&plate, Fill::Solid(faded(palette.stroke_strong, alpha)))?;
    let initial: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
    let color: Color = faded(palette.text_primary, alpha);
    context.draw_text_ink_centred(&initial, TextStyle::CaptionStrong, bounds, color)
}

/// The accent arc on the hub's side of the aimed slot.
fn draw_aim_mark(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    stage: &RingStage,
    angle: f64,
) -> Result<(), RenderError> {
    let at = |angle, radius| stage.point(Point::polar(angle, radius));
    let mut arc = OwnedPath::new();
    arc.move_to(at(angle - 24.0, 40.0)).quad_to(at(angle, 44.0), at(angle + 24.0, 40.0));
    let finish = PathFinish { cap: PathCap::Flat, join: PathJoin::Round, miter_limit: 4.0 };
    context.stroke_path(&arc, 3.0, palette.accent, finish)
}

fn draw_hub_words(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    catalog: &Catalog,
    view: &RingView<'_>,
    stage: &RingStage,
    cancel: bool,
) -> Result<(), RenderError> {
    let LogicalPoint { x, y } = stage.centre;
    let line = |top: f32, height: f32| LogicalRect { left: x - 30.0, top, right: x + 30.0, bottom: top + height };
    if cancel {
        let mark = LogicalRect { left: x - 9.0, top: y - 16.0, right: x + 9.0, bottom: y + 2.0 };
        context.stroke_glyph(&CLOSE, mark, palette.text_primary, finish(style))?;
        let words = words::cancel(catalog);
        context.draw_text(words, TextStyle::Readout, line(y + 2.0, 13.0), palette.text_secondary, TextAlignment::Center)
    } else if let Some(words) = view.centre_words {
        context.draw_text(words, TextStyle::Readout, line(y - 7.0, 13.0), palette.text_secondary, TextAlignment::Center)
    } else {
        Ok(())
    }
}
