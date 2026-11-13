//! Drawing the rail: its column and edge, and a row for each filter with its
//! glyph, its name and how many entries it lets through. The filter shown
//! has the accent wash and a tick at its left; the one under the pointer a
//! plate. Favourites sits under Colours, indented and without a glyph. Under
//! the rows the rail is left bare: the links that remove what is gone and
//! clear the history belong there, once something acts on them.

// -- Crate Imports --
use super::WindowTarget;
use super::draw::{Drawn, Scene};
use super::layout::{Frame, rect};
use super::model::HistoryFilter;
use crate::locale::TextKey;
use crate::render::{Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{centred_box, draw_focus_ring};
use crate::ui::copy::{
    HISTORY_FILTER_ALL, HISTORY_FILTER_COLOURS, HISTORY_FILTER_FAVOURITES, HISTORY_FILTER_MEASURES,
    HISTORY_FILTER_RECORDINGS, HISTORY_FILTER_SCREENSHOTS, HISTORY_FILTER_TEXT,
};
use crate::ui::glyphs::glyph_edit::LETTERS;
use crate::ui::glyphs::glyph_instruments::{EYEDROPPER, RULER, VIDEO};
use crate::ui::glyphs::glyph_set::CAPTURE;
use crate::ui::glyphs::history_glyphs::HISTORY;

/// A row's glyph, its side and how far in it sits; the name starts after it.
const GLYPH_SIDE: f32 = 16.0;
const GLYPH_LEFT: f32 = 8.0;
pub(super) const NAME_LEFT: f32 = 32.0;
/// The room kept between a name and its count, and after the count.
pub(super) const COUNT_GAP: f32 = 8.0;
pub(super) const COUNT_RIGHT: f32 = 8.0;
/// The accent tick on the filter shown.
const TICK_WIDTH: f32 = 3.0;
const TICK_HEIGHT: f32 = 16.0;

/// A filter's name and glyph; Favourites has none.
fn face(filter: HistoryFilter) -> (TextKey, Option<&'static Glyph>) {
    match filter {
        HistoryFilter::All => (HISTORY_FILTER_ALL, Some(&HISTORY)),
        HistoryFilter::Screenshots => (HISTORY_FILTER_SCREENSHOTS, Some(&CAPTURE)),
        HistoryFilter::Recordings => (HISTORY_FILTER_RECORDINGS, Some(&VIDEO)),
        HistoryFilter::Text => (HISTORY_FILTER_TEXT, Some(&LETTERS)),
        HistoryFilter::Colours => (HISTORY_FILTER_COLOURS, Some(&EYEDROPPER)),
        HistoryFilter::Favourites => (HISTORY_FILTER_FAVOURITES, None),
        HistoryFilter::Measures => (HISTORY_FILTER_MEASURES, Some(&RULER)),
    }
}

/// Draw the rail, recording what answers.
pub(super) fn draw_rail(context: &mut RenderContext<'_>, scene: &Scene<'_>, frame: &Frame, drawn: &mut Drawn) -> Result<(), RenderError> {
    let (palette, state) = (scene.palette, scene.state);
    context.fill_rect(frame.rail, palette.surface_raised)?;
    let scale = context.dpi_scale();
    let edge = LogicalRect { left: scale.snap(frame.rail.right) - scale.device_pixel(), right: scale.snap(frame.rail.right), ..frame.rail };
    context.fill_rect(edge, scene.divider())?;
    let counts = state.counts();
    for (filter, place) in frame.rail_items() {
        let target = WindowTarget::Filter(filter);
        let (hovered, pressed) = scene.is_hot(target);
        let selected = state.filter == filter;
        let middle = (place.top + place.bottom) / 2.0;
        if selected {
            let wash = if pressed { palette.accent_wash_strong } else { palette.accent_wash };
            context.fill_shape(&scene.shape(place), Fill::Solid(wash))?;
            let tick = rect(place.left, middle - TICK_HEIGHT / 2.0, place.left + TICK_WIDTH, middle + TICK_HEIGHT / 2.0);
            context.fill_rect(tick, palette.accent)?;
        } else if hovered || pressed {
            context.fill_shape(&scene.shape(place), Fill::Solid(palette.surface_control))?;
        }
        let ink = if selected || hovered || pressed { palette.text_primary } else { palette.text_secondary };
        let (name, glyph) = face(filter);
        if let Some(glyph) = glyph {
            let side = rect(place.left + GLYPH_LEFT, middle - GLYPH_SIDE / 2.0, place.left + GLYPH_LEFT + GLYPH_SIDE, middle + GLYPH_SIDE / 2.0);
            context.stroke_glyph(glyph, centred_box(side, GLYPH_SIDE), ink, scene.finish())?;
        }
        let count = counts.get(filter.place()).copied().unwrap_or(0).to_string();
        let count_width = context.measure_text(&count, TextStyle::Caption).width.ceil();
        let count_box = rect(place.right - COUNT_RIGHT - count_width, place.top, place.right - COUNT_RIGHT, place.bottom);
        context.draw_text(&count, TextStyle::Caption, count_box, palette.text_tertiary, TextAlignment::Trailing)?;
        let words = LogicalRect { left: place.left + NAME_LEFT, right: count_box.left - COUNT_GAP, ..place };
        context.draw_text(scene.catalog.text(name), TextStyle::Body, words, ink, TextAlignment::Leading)?;
        if selected && scene.shows_focus(WindowTarget::Rail) {
            draw_focus_ring(context, palette, scene.style, place, 6.0)?;
        }
        drawn.hits.push((place, target));
    }
    Ok(())
}
