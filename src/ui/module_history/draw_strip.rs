//! Drawing the strip over the list: the search box with its glyph, its hint
//! and a clear button while it holds text, the sort's link to its right, and
//! the hairline under both. The link names the sort the list is in and a
//! click goes to the next. Where the filter has a grid, the view toggle sits
//! at the strip's right end: two segments, the grid and the list, the chosen
//! one on a pressed plate. Two or more selected entries replace the strip
//! (`draw_selection_strip`).

// -- Crate Imports --
use super::WindowTarget;
use super::draw::{Drawn, Scene};
use super::draw_format::{FORMAT_HEIGHT, FORMAT_WIDTH, draw_format};
use super::draw_selection_strip::draw_selection_strip;
use super::grid::HistoryView;
use super::layout::{Frame, rect};
use super::model::HistorySort;
use crate::config::BarStyle;
use crate::locale::TextKey;
use crate::render::{Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{
    FieldLayout, FieldLook, centred_box, control_plate, draw_corner_ticks, draw_focus_ring, draw_text_field_ending,
    field_text_box,
};
use crate::ui::copy::{HISTORY_SEARCH, HISTORY_SORT_NAME, HISTORY_SORT_NEWEST, HISTORY_SORT_OLDEST, HISTORY_SORT_SIZE};
use crate::ui::glyphs::glyph_edit::CLOSE;
use crate::ui::glyphs::glyph_set::{APPS, SEARCH};
use crate::ui::glyphs::glyph_tools::CHEVRON_DOWN;
use crate::ui::glyphs::history_glyphs::LIST;

/// The search glyph's side and how far in it sits, and the room it takes
/// before the text.
const SEARCH_GLYPH_LEFT: f32 = 10.0;
const SEARCH_GLYPH_SIDE: f32 = 16.0;
const SEARCH_LEAD: f32 = 22.0;
/// The clear button: a square at the box's right, its glyph, and the room
/// kept between it and the text.
const CLEAR_SIDE: f32 = 18.0;
const CLEAR_RIGHT: f32 = 6.0;
const CLEAR_GLYPH: f32 = 10.0;
const CLEAR_GAP: f32 = 4.0;
/// The sort link's padding, the room between its words and its chevron, and
/// the chevron's side.
const LINK_PADDING: f32 = 6.0;
const LINK_GAP: f32 = 4.0;
const CHEVRON: f32 = 12.0;
/// The toggle's segments: their width, the room round and between them, and
/// the glyph in each.
const SEGMENT: f32 = 32.0;
const TOGGLE_INSET: f32 = 2.0;
const TOGGLE_GLYPH: f32 = 16.0;
/// The room between the copy format and the sort's link.
const FORMAT_GAP: f32 = 8.0;

/// The name of `sort`.
fn sort_name(sort: HistorySort) -> TextKey {
    match sort {
        HistorySort::Newest => HISTORY_SORT_NEWEST,
        HistorySort::Oldest => HISTORY_SORT_OLDEST,
        HistorySort::Name => HISTORY_SORT_NAME,
        HistorySort::Size => HISTORY_SORT_SIZE,
    }
}

/// Draw the strip, recording what answers.
pub(super) fn draw_strip(context: &mut RenderContext<'_>, scene: &Scene<'_>, frame: &Frame, drawn: &mut Drawn) -> Result<(), RenderError> {
    if scene.state.selection_len() > 1 {
        return draw_selection_strip(context, scene, frame, drawn);
    }
    context.fill_rect(frame.strip_rule(), scene.divider())?;
    let words = scene.catalog.text(sort_name(scene.state.sort));
    let words_width = context.measure_text(words, TextStyle::Caption).width.ceil();
    let link_width = LINK_PADDING * 2.0 + words_width + LINK_GAP + CHEVRON;
    // The Colours view's copy format sits left of the sort's link.
    let beside = if scene.state.colours_view() { FORMAT_WIDTH + FORMAT_GAP } else { 0.0 };
    let (field, room, toggle) = frame.strip_parts(link_width + beside, scene.state.shows_toggle());
    let link = LogicalRect { left: room.right - link_width, ..room };
    draw_search(context, scene, field, drawn)?;
    if beside > 0.0 {
        let top = room.top + (room.height() - FORMAT_HEIGHT) / 2.0;
        draw_format(context, scene, rect(room.left, top, room.left + FORMAT_WIDTH, top + FORMAT_HEIGHT), drawn)?;
    }
    draw_sort(context, scene, link, (words, words_width), drawn)?;
    match toggle {
        Some(track) => draw_toggle(context, scene, track, drawn),
        None => Ok(()),
    }
}

/// The view toggle in `track`: a segment for each view, the chosen one lit.
fn draw_toggle(context: &mut RenderContext<'_>, scene: &Scene<'_>, track: LogicalRect, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let shape = control_plate(scene.style, track, 6.0);
    context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
    context.outline_shape(&shape, palette.stroke_subtle)?;
    for (index, view) in HistoryView::BOTH.into_iter().enumerate() {
        let left = track.left + TOGGLE_INSET + index as f32 * (SEGMENT + TOGGLE_INSET);
        let part = rect(left, track.top + TOGGLE_INSET, left + SEGMENT, track.bottom - TOGGLE_INSET);
        let target = WindowTarget::ViewChoice(view);
        let (hovered, pressed) = scene.is_hot(target);
        let chosen = scene.state.view() == view;
        let plate = match (chosen || pressed, hovered) {
            (true, _) => Some(palette.surface_pressed),
            (false, true) => Some(palette.plate_hover),
            (false, false) => None,
        };
        if let Some(plate) = plate {
            context.fill_shape(&control_plate(scene.style, part, 4.0), Fill::Solid(plate))?;
        }
        if chosen && scene.style == BarStyle::Console {
            draw_corner_ticks(context, palette, part)?;
        }
        let glyph: &Glyph = if view == HistoryView::Grid { &APPS } else { &LIST };
        let ink = if chosen { palette.text_primary } else { palette.text_secondary };
        context.stroke_glyph(glyph, centred_box(part, TOGGLE_GLYPH), ink, scene.finish())?;
        drawn.hits.push((part, target));
    }
    if scene.shows_focus(WindowTarget::Toggle) {
        draw_focus_ring(context, palette, scene.style, track, 6.0)?;
    }
    drawn.hits.push((track, WindowTarget::Toggle));
    Ok(())
}

/// The search box at `field`.
fn draw_search(context: &mut RenderContext<'_>, scene: &Scene<'_>, field: LogicalRect, drawn: &mut Drawn) -> Result<(), RenderError> {
    let (palette, search) = (scene.palette, &scene.state.search);
    let focused = scene.focus == Some(WindowTarget::Search);
    let look = FieldLook {
        text: search.text(),
        placeholder: scene.catalog.text(HISTORY_SEARCH),
        editing: focused.then_some(search),
        refused: false,
        disabled: false,
        lead: SEARCH_LEAD,
        scroll: if focused { scene.text_scroll } else { 0.0 },
    };
    let middle = (field.top + field.bottom) / 2.0;
    let button = rect(field.right - CLEAR_RIGHT - CLEAR_SIDE, middle - CLEAR_SIDE / 2.0, field.right - CLEAR_RIGHT, middle + CLEAR_SIDE / 2.0);
    let has_text = !search.is_empty();
    // The text and its caret end before the clear button.
    let text_right = if has_text { button.left - CLEAR_GAP } else { field_text_box(field, SEARCH_LEAD).right };
    match draw_text_field_ending(context, palette, scene.style, field, text_right, &look)? {
        Some(shown) => {
            drawn.search_layout = Some(shown.layout.clone());
            drawn.caret = Some(shown);
        }
        None => {
            let inner = LogicalRect { right: text_right, ..field_text_box(field, SEARCH_LEAD) };
            let stops = context.caret_stops(search.text(), TextStyle::Body);
            drawn.search_layout = Some(FieldLayout::new(inner, inner.left, &stops));
        }
    }
    let left = field.left + SEARCH_GLYPH_LEFT;
    let glyph = rect(left, middle - SEARCH_GLYPH_SIDE / 2.0, left + SEARCH_GLYPH_SIDE, middle + SEARCH_GLYPH_SIDE / 2.0);
    context.stroke_glyph(&SEARCH, glyph, palette.text_secondary, scene.finish())?;
    if has_text {
        let target = WindowTarget::SearchClear;
        let (hovered, pressed) = scene.is_hot(target);
        if hovered || pressed {
            context.fill_shape(&scene.shape(button), Fill::Solid(palette.surface_pressed))?;
        }
        let ink = if hovered || pressed { palette.text_primary } else { palette.text_secondary };
        context.stroke_glyph(&CLOSE, centred_box(button, CLEAR_GLYPH), ink, scene.finish())?;
        drawn.hits.push((button, target));
    }
    drawn.hits.push((field, WindowTarget::Search));
    Ok(())
}

/// The sort's link at `link`: its plate under the pointer, the name of the
/// sort, and a chevron.
fn draw_sort(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    link: LogicalRect,
    (words, words_width): (&str, f32),
    drawn: &mut Drawn,
) -> Result<(), RenderError> {
    let palette = scene.palette;
    let target = WindowTarget::Sort;
    let (hovered, pressed) = scene.is_hot(target);
    if hovered || pressed {
        let plate = if pressed { palette.surface_pressed } else { palette.surface_control };
        context.fill_shape(&control_plate(scene.style, link, 4.0), Fill::Solid(plate))?;
    }
    let ink = if hovered || pressed { palette.text_primary } else { palette.text_secondary };
    let text = LogicalRect { left: link.left + LINK_PADDING, right: link.left + LINK_PADDING + words_width + 1.0, ..link };
    context.draw_text(words, TextStyle::Caption, text, ink, TextAlignment::Leading)?;
    let chevron = LogicalRect { left: link.right - LINK_PADDING - CHEVRON, right: link.right - LINK_PADDING, ..centred_box(link, CHEVRON) };
    context.stroke_glyph(&CHEVRON_DOWN, chevron, ink, scene.finish())?;
    if scene.shows_focus(target) {
        draw_focus_ring(context, palette, scene.style, link, 6.0)?;
    }
    drawn.hits.push((link, target));
    Ok(())
}
