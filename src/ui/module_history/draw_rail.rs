//! Drawing the rail: its column and edge, and a row for each filter with its
//! glyph, its name and how many entries it lets through. The filter shown
//! has the accent wash and a tick at its left; the one under the pointer a
//! plate. Favourites sits under Colours, indented and without a glyph. At
//! the rail's foot, Clear history (a cross) clears what the filter shown
//! lists, after its confirm, which opens in its place and names the
//! clipboard-only images that go; Favourites offers no Clear. Over it, while
//! any file is missing, Remove missing counts them.

// -- Crate Imports --
use super::WindowTarget;
use super::confirm::Asked;
use super::draw::{Drawn, Scene};
use super::draw_confirm::{CONFIRM_BUTTON, draw_confirm_buttons, draw_confirm_plate};
use super::layout::{Frame, RAIL_LINK, rect};
use super::model::HistoryFilter;
use crate::locale::{Catalog, TextKey};
use crate::render::{Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{centred_box, control_plate, draw_focus_ring, wrap};
use crate::ui::copy::{
    HISTORY_CLEAR_GO, HISTORY_CLEAR_HISTORY, HISTORY_CLEAR_IMAGES, HISTORY_CLEAR_QUESTION, HISTORY_CLEAR_QUESTION_IMAGES,
    HISTORY_CLEAR_RESULTS, HISTORY_CLEAR_RESULTS_IMAGES,
    HISTORY_FILTER_ALL, HISTORY_FILTER_COLOURS, HISTORY_FILTER_FAVOURITES, HISTORY_FILTER_MEASURES,
    HISTORY_FILTER_RECORDINGS, HISTORY_FILTER_SCREENSHOTS, HISTORY_FILTER_TEXT, HISTORY_REMOVE_MISSING,
};
use crate::ui::glyphs::glyph_edit::{CLOSE, LETTERS};
use crate::ui::glyphs::glyph_instruments::{EYEDROPPER, RULER, VIDEO};
use crate::ui::glyphs::glyph_set::CAPTURE;
use crate::ui::glyphs::history_glyphs::HISTORY;

/// The confirm's padding, a line of its question, and the room over its
/// buttons; a link's padding, its glyph and the room after it.
pub(super) const CONFIRM_PADDING: f32 = 8.0;
pub(super) const QUESTION_LINE: f32 = 16.0;
const QUESTION_GAP: f32 = 8.0;
const LINK_PADDING: f32 = 6.0;
const LINK_GLYPH: f32 = 14.0;
const LINK_GAP: f32 = 4.0;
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
    draw_links(context, scene, frame, drawn)
}

/// What the confirm of a Clear asks: how many entries go and, when there
/// are any, how many clipboard-only images among them. While a search is
/// typed (`results`), the entries are the ones it shows, and it says so.
pub(super) fn clear_question(catalog: &Catalog, (entries, images): (usize, usize), results: bool) -> String {
    let (plain, with_images) =
        if results { (HISTORY_CLEAR_RESULTS, HISTORY_CLEAR_RESULTS_IMAGES) } else { (HISTORY_CLEAR_QUESTION, HISTORY_CLEAR_QUESTION_IMAGES) };
    if images == 0 {
        return catalog.count(plain, entries, []);
    }
    let named = catalog.count(HISTORY_CLEAR_IMAGES, images, []);
    catalog.count(with_images, entries, [&named])
}

/// The rail's links at its foot, or the confirm of a Clear in the place of
/// its link.
fn draw_links(context: &mut RenderContext<'_>, scene: &Scene<'_>, frame: &Frame, drawn: &mut Drawn) -> Result<(), RenderError> {
    let (palette, state) = (scene.palette, scene.state);
    let missing = state.missing_keys().len();
    let asked = match state.confirm().map(|confirm| &confirm.asked) {
        Some(Asked::Clear { keys, images }) => Some((keys.len(), *images)),
        _ => None,
    };
    let inner = frame.rail_items().first().map_or(0.0, |(_, place)| place.width()) - 2.0 * CONFIRM_PADDING;
    let lines = asked.map(|counts| {
        let measure = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        wrap(&measure, &clear_question(scene.catalog, counts, state.searching()), inner)
    });
    let clear_height = match (&lines, state.offers_clear()) {
        (_, false) => 0.0,
        (Some(lines), true) => 2.0 * CONFIRM_PADDING + lines.len() as f32 * QUESTION_LINE + QUESTION_GAP + CONFIRM_BUTTON,
        (None, true) => RAIL_LINK,
    };
    let (missing_link, clear) = frame.rail_links(missing > 0, clear_height);
    if let Some(link) = missing_link {
        let words = scene.catalog.fill(HISTORY_REMOVE_MISSING, [&missing.to_string()]);
        draw_link(context, scene, (link, WindowTarget::RemoveMissing), (None, &words), drawn)?;
    }
    if !state.offers_clear() {
        return Ok(());
    }
    let Some(lines) = lines else {
        let words = scene.catalog.text(HISTORY_CLEAR_HISTORY);
        return draw_link(context, scene, (clear, WindowTarget::ClearHistory), (Some(&CLOSE), words), drawn);
    };
    draw_confirm_plate(context, scene, clear)?;
    let left = clear.left + CONFIRM_PADDING;
    let mut top = clear.top + CONFIRM_PADDING;
    for line in &lines {
        let place = rect(left, top, left + inner, top + QUESTION_LINE);
        context.draw_text(line, TextStyle::Caption, place, palette.text_primary, TextAlignment::Leading)?;
        top += QUESTION_LINE;
    }
    let go = scene.catalog.text(HISTORY_CLEAR_GO);
    draw_confirm_buttons(context, scene, (left, top + QUESTION_GAP, inner), go, &mut drawn.hits)?;
    Ok(())
}

/// One link of the rail at `bounds` answering as `target`: its words, after
/// a glyph when it has one, a plate under the pointer, a ring with the focus.
fn draw_link(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    (bounds, target): (LogicalRect, WindowTarget),
    (glyph, words): (Option<&Glyph>, &str),
    drawn: &mut Drawn,
) -> Result<(), RenderError> {
    let palette = scene.palette;
    let (hovered, pressed) = scene.is_hot(target);
    if hovered || pressed {
        let plate = if pressed { palette.surface_pressed } else { palette.surface_control };
        context.fill_shape(&control_plate(scene.style, bounds, 4.0), Fill::Solid(plate))?;
    }
    let ink = if hovered || pressed { palette.text_primary } else { palette.text_secondary };
    let mut left = bounds.left + LINK_PADDING;
    if let Some(glyph) = glyph {
        context.stroke_glyph(glyph, centred_box(LogicalRect { left, right: left + LINK_GLYPH, ..bounds }, LINK_GLYPH), ink, scene.finish())?;
        left += LINK_GLYPH + LINK_GAP;
    }
    context.draw_text(words, TextStyle::Caption, LogicalRect { left, right: bounds.right - LINK_PADDING, ..bounds }, ink, TextAlignment::Leading)?;
    if scene.shows_focus(target) {
        draw_focus_ring(context, palette, scene.style, bounds, 6.0)?;
    }
    drawn.hits.push((bounds, target));
    Ok(())
}
