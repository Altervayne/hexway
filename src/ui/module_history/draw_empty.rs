//! What the list says when it shows no row, centred in it: a history that
//! holds nothing names the capture key under a hexagon with its clock; a
//! search that found nothing says what it looked for and offers to clear
//! it; a filter that holds nothing says so and offers every entry back.

// -- Crate Imports --
use super::WindowTarget;
use super::draw::{Drawn, Scene};
use super::layout::rect;
use super::model::HistoryFilter;
use super::state::Empty;
use crate::config::Module;
use crate::locale::TextKey;
use crate::render::{
    Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle,
};
use crate::ui::controls::{ButtonKind, ButtonState, BUTTON_HEIGHT, button_width, centred_box, draw_button, draw_focus_ring, wrap};
use crate::ui::copy::{
    HISTORY_CLEAR_SEARCH, HISTORY_NONE_COLOURS, HISTORY_NONE_FAVOURITES, HISTORY_NONE_MEASURES, HISTORY_NONE_RECORDINGS,
    HISTORY_NONE_SCREENSHOTS, HISTORY_NONE_TEXT, HISTORY_NOTHING, HISTORY_NO_MATCH, HISTORY_PRESS_CHORD, HISTORY_PRESS_KEY,
    HISTORY_SHOW_ALL,
};
use crate::ui::glyphs::glyph_set::SEARCH;
use crate::ui::glyphs::history_glyphs::HISTORY;
use crate::ui::status::middle_trimmed;

/// The hexagon over an empty list's words, and the gaps and lines around it.
const HEXAGON: (f32, f32) = (40.0, 34.0);
const HEXAGON_GLYPH: f32 = 20.0;
const LINE: f32 = 20.0;
const HINT_LINE: f32 = 16.0;
/// The gap under the hexagon and the line of a history with nothing; the one
/// above a button.
const GAP: f32 = 8.0;
const BUTTON_GAP: f32 = 10.0;
/// The hint under an empty history wraps within this width, in at most this
/// many lines; a line of words keeps this far from the list's sides.
const HINT_WIDTH: f32 = 280.0;
const HINT_LINES: usize = 2;
const SIDE: f32 = 16.0;

/// The words of a filter that holds nothing.
fn none_words(filter: HistoryFilter) -> TextKey {
    match filter {
        HistoryFilter::All | HistoryFilter::Screenshots => HISTORY_NONE_SCREENSHOTS,
        HistoryFilter::Recordings => HISTORY_NONE_RECORDINGS,
        HistoryFilter::Text => HISTORY_NONE_TEXT,
        HistoryFilter::Colours => HISTORY_NONE_COLOURS,
        HistoryFilter::Favourites => HISTORY_NONE_FAVOURITES,
        HistoryFilter::Measures => HISTORY_NONE_MEASURES,
    }
}

/// Draw what an empty list says in `list`, for `empty`.
pub(super) fn draw_empty(context: &mut RenderContext<'_>, scene: &Scene<'_>, list: LogicalRect, empty: Empty, drawn: &mut Drawn) -> Result<(), RenderError> {
    match empty {
        Empty::Nothing => draw_nothing(context, scene, list),
        Empty::NoMatch => {
            let query = scene.state.search.text().trim();
            let room = list.width() - SIDE * 2.0;
            let said = scene.catalog.fill(HISTORY_NO_MATCH, [query]);
            let said = middle_trimmed(&said, room, &|text| context.measure_text(text, TextStyle::Body).width);
            let height = HEXAGON.1 + BUTTON_GAP + LINE + BUTTON_GAP + BUTTON_HEIGHT;
            let top = list.top + ((list.height() - height) / 2.0).max(0.0);
            draw_hexagon(context, scene, list, top, &SEARCH)?;
            let line = top + HEXAGON.1 + BUTTON_GAP;
            draw_line(context, scene, list, line, &said)?;
            draw_action(context, scene, (list, line + LINE + BUTTON_GAP), (HISTORY_CLEAR_SEARCH, WindowTarget::ClearSearch), drawn)
        }
        Empty::Filter(filter) => {
            let height = LINE + BUTTON_GAP + BUTTON_HEIGHT;
            let top = list.top + ((list.height() - height) / 2.0).max(0.0);
            draw_line(context, scene, list, top, scene.catalog.text(none_words(filter)))?;
            draw_action(context, scene, (list, top + LINE + BUTTON_GAP), (HISTORY_SHOW_ALL, WindowTarget::ShowAll), drawn)
        }
    }
}

/// A history with nothing in it: the hexagon, "nothing yet", and how to
/// capture, which names the capture key.
fn draw_nothing(context: &mut RenderContext<'_>, scene: &Scene<'_>, list: LogicalRect) -> Result<(), RenderError> {
    let palette = scene.palette;
    // Without Hexsnap there is no key to press.
    let hint = match scene.state.capture_key() {
        _ if scene.state.not_added.has(Module::Hexsnap) => String::new(),
        Some(key) => scene.catalog.fill(HISTORY_PRESS_CHORD, [key]),
        None => scene.catalog.text(HISTORY_PRESS_KEY).to_owned(),
    };
    let caption = |text: &str| context.measure_text(text, TextStyle::Caption).width;
    let hint: Vec<String> = wrap(&caption, &hint, HINT_WIDTH).into_iter().take(HINT_LINES).collect();
    let height = HEXAGON.1 + GAP + LINE + GAP + HINT_LINE * hint.len() as f32;
    let top = list.top + ((list.height() - height) / 2.0).max(0.0);
    draw_hexagon(context, scene, list, top, &HISTORY)?;
    let mut line = top + HEXAGON.1 + GAP;
    let words = rect(list.left + SIDE, line, list.right - SIDE, line + LINE);
    context.draw_text(scene.catalog.text(HISTORY_NOTHING), TextStyle::Body, words, palette.text_secondary, TextAlignment::Center)?;
    line += LINE + GAP;
    for text in &hint {
        let place = rect(list.left + SIDE, line, list.right - SIDE, line + HINT_LINE);
        context.draw_text(text, TextStyle::Caption, place, palette.text_tertiary, TextAlignment::Center)?;
        line += HINT_LINE;
    }
    Ok(())
}

/// The hexagon of an empty list at `top`, with `glyph` in it.
fn draw_hexagon(context: &mut RenderContext<'_>, scene: &Scene<'_>, list: LogicalRect, top: f32, glyph: &Glyph) -> Result<(), RenderError> {
    let left = (list.left + list.right - HEXAGON.0) / 2.0;
    let bounds = rect(left, top, left + HEXAGON.0, top + HEXAGON.1);
    let shape = Shape::Hexagon { bounds, point_depth: 10.0, axis: ShapeAxis::Horizontal };
    context.fill_shape(&shape, Fill::Solid(scene.palette.surface_control))?;
    context.stroke_glyph(glyph, centred_box(bounds, HEXAGON_GLYPH), scene.palette.text_tertiary, scene.finish())
}

/// A line of body words centred across `list` at `top`.
fn draw_line(context: &mut RenderContext<'_>, scene: &Scene<'_>, list: LogicalRect, top: f32, words: &str) -> Result<(), RenderError> {
    let place = rect(list.left + SIDE, top, list.right - SIDE, top + LINE);
    context.draw_text(words, TextStyle::Body, place, scene.palette.text_secondary, TextAlignment::Center)
}

/// A button of an empty list, centred across `list` at `top`.
fn draw_action(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    (list, top): (LogicalRect, f32),
    (label, target): (TextKey, WindowTarget),
    drawn: &mut Drawn,
) -> Result<(), RenderError> {
    let label = scene.catalog.text(label);
    let width = button_width(context, label, false);
    let left = ((list.left + list.right - width) / 2.0).floor();
    let bounds = rect(left, top, left + width, top + BUTTON_HEIGHT);
    let (hovered, pressed) = scene.is_hot(target);
    let state = ButtonState { hovered, pressed, disabled: false, small: false };
    draw_button(context, scene.palette, scene.style, bounds, label, ButtonKind::Plain, state)?;
    if scene.shows_focus(target) {
        draw_focus_ring(context, scene.palette, scene.style, bounds, 6.0)?;
    }
    drawn.hits.push((bounds, target));
    Ok(())
}
