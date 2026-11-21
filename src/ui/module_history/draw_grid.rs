//! Drawing a line of the grid: each cell's plate (a wash while hovered,
//! pressed or selected), its well with the picture or the kind's glyph, a
//! recording's play badge and length, an edited still's pen mark, the strip
//! over the bottom of the well that says what is amiss with the file, a check
//! badge and a 2 DIP accent outline while selected, the focus ring a key
//! leaves, and the caption: the time (with the date past yesterday) and the
//! pixels or the length. A picture is drawn one pixel to one pixel, as the
//! row's is. The well is shared with the detail sheet's preview.

// -- Crate Imports --
use super::WindowTarget;
use super::draw::{Drawn, Scene};
use super::grid::{CELL_HEIGHT, CELL_INSET, CELL_WELL, CELL_WIDTH, cell_left};
use super::layout::rect;
use super::model::{DayGroup, FactLabel, Strip, WindowItem};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle};
use crate::ui::controls::{centred_box, control_plate, draw_focus_ring};
use crate::ui::copy::{
    HISTORY_CHANGED, HISTORY_DRIVE_ABSENT, HISTORY_MISSING, HISTORY_NETWORK, HISTORY_NOT_KEPT, clock_time,
};
use crate::ui::glyphs::editor_glyphs::PEN;
use crate::ui::glyphs::glyph_edit::CHECK;
use crate::ui::glyphs::glyph_instruments::VIDEO;
use crate::ui::glyphs::glyph_tools::CLIPBOARD;
use crate::ui::glyphs::place_glyphs::PICTURES;
use crate::ui::glyphs::shell_glyphs::BALLOON_WARNING;
use crate::ui::status::{RowThumb, Well, draw_badge, draw_length, short_date};

/// The strip over a well's foot, its side padding, and its marks.
const STRIP_HEIGHT: f32 = 20.0;
const STRIP_PADDING: f32 = 6.0;
const MARK: f32 = 12.0;
const MARK_GAP: f32 = 4.0;
/// The alpha of the plate under a strip.
const STRIP_ALPHA: f32 = 0.86;
/// The picture glyph in a cell's well, and the caption's padding and top.
const WELL_GLYPH: f32 = 28.0;
const CAPTION_PADDING: f32 = 6.0;
const CAPTION_TOP: f32 = 3.0;
const CAPTION_HEIGHT: f32 = 16.0;
/// The check badge: its size and how far in from the well's corner it sits.
const CHECK_WIDTH: f32 = 18.0;
const CHECK_HEIGHT: f32 = 16.0;
const CHECK_INSET: f32 = 3.0;
/// The pen mark of an edited still: its size and its inset from the well's top right.
const EDITED_WIDTH: f32 = 20.0;
const EDITED_HEIGHT: f32 = 18.0;
const EDITED_INSET: f32 = 4.0;

/// The cells of the line at `top` holding `count` entries of section
/// `section` from `first`, slid `pan` left, hit where `list` shows them.
pub(super) fn draw_cells(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    (main, list): (LogicalRect, LogicalRect),
    (top, section, first, count): (f32, usize, usize, usize),
    (pan, drawn): (f32, &mut Drawn),
) -> Result<(), RenderError> {
    let Some(section) = scene.state.section(section) else {
        return Ok(());
    };
    for column in 0..count {
        let Some(item) = section.items.get(first + column).and_then(|place| scene.state.item(*place)) else {
            continue;
        };
        let left = cell_left(main.left, column) - pan;
        let cell = rect(left, top + CELL_INSET, left + CELL_WIDTH, top + CELL_INSET + CELL_HEIGHT);
        if cell.right <= list.left || cell.left >= list.right {
            continue;
        }
        draw_cell(context, scene, cell, (item, section.group), drawn)?;
        let shown = LogicalRect {
            left: cell.left.max(list.left),
            top: cell.top.max(list.top),
            right: cell.right.min(list.right),
            bottom: cell.bottom.min(list.bottom),
        };
        drawn.hits.push((shown, WindowTarget::Row(item.row.key)));
    }
    Ok(())
}

/// One cell at `cell`.
fn draw_cell(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    cell: LogicalRect,
    (item, group): (&WindowItem, Option<DayGroup>),
    drawn: &mut Drawn,
) -> Result<(), RenderError> {
    let (state, palette, key) = (scene.state, scene.palette, item.row.key);
    drawn.on_screen.push(key);
    let (hovered, pressed) = scene.is_hot(WindowTarget::Row(key));
    let selected = state.is_selected(key);
    let wash = match (selected, pressed, hovered) {
        (true, ..) => Some(palette.accent_wash),
        (_, true, _) => Some(palette.surface_pressed),
        (_, _, true) => Some(palette.surface_control),
        _ => None,
    };
    if let Some(wash) = wash {
        context.fill_shape(&control_plate(scene.style, cell, 6.0), Fill::Solid(wash))?;
    }
    let well = LogicalRect { bottom: cell.top + CELL_WELL, ..cell };
    draw_picture_well(context, scene, well, (item, state.thumb_of(key, item.row.thumb)), WELL_GLYPH)?;
    if item.edited() {
        draw_edited_mark(context, scene, well)?;
    }
    if selected {
        let inset = LogicalRect { left: well.left + 1.0, top: well.top + 1.0, right: well.right - 1.0, bottom: well.bottom - 1.0 };
        context.stroke_shape(&control_plate(scene.style, inset, 3.0), 2.0, palette.accent)?;
        draw_check_badge(context, scene, (well.left + CHECK_INSET + 1.0, well.top + CHECK_INSET + 1.0))?;
    }
    if scene.focus == Some(WindowTarget::List) && scene.focus_visible && state.cursor() == Some(key) {
        draw_focus_ring(context, palette, scene.style, well, 4.0)?;
    }
    let words = caption(context, scene, item, group);
    let ink = if item.strip == Some(Strip::Missing) { palette.text_tertiary } else { palette.text_secondary };
    let line = LogicalRect {
        left: cell.left + CAPTION_PADDING,
        top: well.bottom + CAPTION_TOP,
        right: cell.right - CAPTION_PADDING,
        bottom: well.bottom + CAPTION_TOP + CAPTION_HEIGHT,
    };
    context.draw_text(&words, TextStyle::Caption, line, ink, TextAlignment::Leading)
}

/// The caption under a cell: the time, the date before it past yesterday,
/// and the length of a recording or the pixels of a still after it, as many
/// of those as fit.
fn caption(context: &RenderContext<'_>, scene: &Scene<'_>, item: &WindowItem, group: Option<DayGroup>) -> String {
    let time = item.at.map(clock_time).unwrap_or_default();
    let past_yesterday = group.is_none_or(|group| matches!(group, DayGroup::ThisWeek | DayGroup::Earlier));
    let date = item.day.filter(|_| past_yesterday).map(|day| short_date(scene.catalog, day));
    let measure = item.fact(FactLabel::Length).or_else(|| item.fact(FactLabel::Pixels));
    let when = |with_date: bool| match (&date, with_date) {
        (Some(date), true) if !time.is_empty() => format!("{date}, {time}"),
        (Some(date), true) => date.clone(),
        _ => time.clone(),
    };
    let join = |when: String| match measure {
        Some(measure) if !when.is_empty() => format!("{when} - {measure}"),
        Some(measure) => measure.to_owned(),
        None => when,
    };
    let room = CELL_WIDTH - 2.0 * CAPTION_PADDING;
    let candidates = [join(when(true)), join(when(false)), when(false)];
    let fits = |text: &String| context.measure_text(text, TextStyle::Caption).width <= room;
    candidates.iter().find(|text| fits(text)).or(candidates.last()).cloned().unwrap_or_default()
}

/// The well of a picture entry at `well`: its frame, the picture (or `glyph`
/// DIPs of the kind's glyph while there is none), a recording's play badge and
/// length, and the strip over its foot while its file is amiss.
pub(super) fn draw_picture_well(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    well: LogicalRect,
    (item, thumb): (&WindowItem, RowThumb),
    glyph: f32,
) -> Result<(), RenderError> {
    let (palette, style) = (scene.palette, scene.style);
    let shape = control_plate(style, well, 4.0);
    context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
    context.outline_shape(&shape, palette.stroke_subtle)?;
    let pixel = context.dpi_scale().device_pixel();
    let inner = LogicalRect { left: well.left + pixel, top: well.top + pixel, right: well.right - pixel, bottom: well.bottom - pixel };
    let loading = match thumb {
        RowThumb::Loading => true,
        RowThumb::Image(key) => !context.image_failed(key),
        RowThumb::None => false,
    };
    let drawn = match thumb {
        RowThumb::Image(key) => context.draw_image(key, inner, 1.0)?,
        _ => false,
    };
    let row = &item.row;
    match row.well {
        Well::Picture if !drawn => context.stroke_glyph(&PICTURES, centred_box(inner, glyph), palette.text_tertiary, scene.finish())?,
        Well::Video if !drawn => context.stroke_glyph(&VIDEO, centred_box(inner, glyph), palette.text_tertiary, scene.finish())?,
        _ => {}
    }
    let strip = item.strip.is_some();
    if row.well == Well::Video && (drawn || !loading) {
        let above = if strip { LogicalRect { bottom: inner.bottom - STRIP_HEIGHT, ..inner } } else { inner };
        draw_badge(context, palette, above)?;
        if let Some(length) = row.length.as_ref().filter(|_| drawn) {
            // With the strip up, the length rides the well's top.
            let place = if strip { LogicalRect { bottom: inner.top + 18.0, ..inner } } else { inner };
            draw_length(context, palette, style, place, length)?;
        }
    }
    match item.strip {
        Some(kind) => draw_state_strip(context, scene, inner, kind),
        None => Ok(()),
    }
}

/// The strip over the foot of `inner`: a mark and the words for `kind`.
fn draw_state_strip(context: &mut RenderContext<'_>, scene: &Scene<'_>, inner: LogicalRect, kind: Strip) -> Result<(), RenderError> {
    let palette: &Palette = scene.palette;
    let strip = LogicalRect { top: inner.bottom - STRIP_HEIGHT, ..inner };
    context.fill_rect(strip, palette.surface_base.with_alpha(STRIP_ALPHA))?;
    let (mark, mark_ink, key, ink) = match kind {
        Strip::Changed => (None, palette.text_secondary, HISTORY_CHANGED, palette.text_secondary),
        Strip::Missing => (Some(&BALLOON_WARNING), palette.status_critical, HISTORY_MISSING, palette.status_critical),
        Strip::DriveAbsent => (Some(&BALLOON_WARNING), palette.text_tertiary, HISTORY_DRIVE_ABSENT, palette.text_tertiary),
        Strip::NotKept => (Some(&CLIPBOARD), palette.text_tertiary, HISTORY_NOT_KEPT, palette.text_secondary),
        Strip::Network => (None, palette.text_secondary, HISTORY_NETWORK, palette.text_secondary),
    };
    context.with_clip(strip, |context| {
        let mut words = LogicalRect { left: strip.left + STRIP_PADDING, ..strip };
        if let Some(glyph) = mark {
            let place = centred_box(LogicalRect { left: words.left, right: words.left + MARK, ..strip }, MARK);
            context.stroke_glyph(glyph, place, mark_ink, scene.finish())?;
            words.left += MARK + MARK_GAP;
        }
        context.draw_text(scene.catalog.text(key), TextStyle::Caption, words, ink, TextAlignment::Leading)
    })
}

/// The pen mark of an edited still: a hexagon on the well's top right, over
/// whatever the thumbnail shows, with the accent pen in it.
fn draw_edited_mark(context: &mut RenderContext<'_>, scene: &Scene<'_>, well: LogicalRect) -> Result<(), RenderError> {
    let (left, top) = (well.right - EDITED_INSET - EDITED_WIDTH, well.top + EDITED_INSET);
    let badge = rect(left, top, left + EDITED_WIDTH, top + EDITED_HEIGHT);
    let shape = Shape::Hexagon { bounds: badge, point_depth: 5.0, axis: ShapeAxis::Horizontal };
    context.fill_shape(&shape, Fill::Solid(scene.palette.surface_base.with_alpha(STRIP_ALPHA)))?;
    context.stroke_glyph(&PEN, centred_box(badge, MARK), scene.palette.accent, scene.finish())
}

/// The check badge, a hexagon of the accent with a tick, its corner at `from`.
pub(super) fn draw_check_badge(context: &mut RenderContext<'_>, scene: &Scene<'_>, from: (f32, f32)) -> Result<(), RenderError> {
    let badge = rect(from.0, from.1, from.0 + CHECK_WIDTH, from.1 + CHECK_HEIGHT);
    let shape = Shape::Hexagon { bounds: badge, point_depth: 5.0, axis: ShapeAxis::Horizontal };
    context.fill_shape(&shape, Fill::Solid(scene.palette.accent))?;
    context.stroke_glyph(&CHECK, centred_box(badge, MARK), scene.palette.on_accent, scene.finish())
}
