//! Drawing the docked column while two or more entries are selected, where
//! the sheet of one has nothing to show: how many are selected, Remove across
//! the column and, under it, Delete files in the critical colour (dimmed when
//! none of their files may go), or its confirm while it asks. The buttons
//! answer as the selection strip's do, each under a target of its own so only
//! the one the pointer is on lights.

// -- Crate Imports --
use super::WindowTarget;
use super::confirm::Asked;
use super::draw::{Drawn, Scene};
use super::draw_confirm::{CONFIRM_BUTTON, draw_confirm_buttons, draw_confirm_plate};
use super::draw_sheet::draw_glyph_words;
use super::layout::Frame;
use super::sheet::{CONFIRM_PADDING, HEADER_ROW, PADDING};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, ButtonState, draw_button, wrap};
use crate::ui::copy::{HISTORY_DELETE_FILES, HISTORY_RECYCLE_GO, HISTORY_RECYCLE_MANY, HISTORY_REMOVE, HISTORY_SELECTED};
use crate::ui::glyphs::glyph_edit::CLOSE;

/// The count's line, and a line of the confirm's question.
const COUNT_HEIGHT: f32 = 20.0;
const QUESTION_LINE: f32 = 16.0;
/// The room between the parts of the column.
const GAP: f32 = 8.0;

/// Draw the column of a selection of several, when the frame docks one.
pub(super) fn draw_selected_column(context: &mut RenderContext<'_>, scene: &Scene<'_>, frame: &Frame, drawn: &mut Drawn) -> Result<(), RenderError> {
    let Some(dock) = frame.dock.filter(|_| !scene.state.colours_view()) else {
        return Ok(());
    };
    let palette = scene.palette;
    context.fill_rect(dock, palette.surface_raised)?;
    if let Some(rule) = frame.dock_rule() {
        context.fill_rect(rule, scene.divider())?;
    }
    let (left, right) = (dock.left + PADDING, dock.right - PADDING);
    let across = |top: f32, height: f32| LogicalRect { left, top, right, bottom: top + height };
    let count = across(dock.top + PADDING + HEADER_ROW, COUNT_HEIGHT);
    let total = scene.catalog.fill(HISTORY_SELECTED, [&scene.state.selection_len().to_string()]);
    context.with_clip(count, |context| context.draw_text(&total, TextStyle::BodyStrong, count, palette.text_primary, TextAlignment::Leading))?;
    let remove = across(count.bottom + GAP, CONFIRM_BUTTON);
    let mut hits = Vec::new();
    // While Delete files asks, the confirm is all there is under the count, as in the strip.
    if let Some(Asked::DeleteMany(keys)) = scene.state.confirm().map(|confirm| &confirm.asked) {
        draw_question(context, scene, remove, keys.len(), &mut hits)?;
    } else {
        let (hovered, pressed) = scene.is_hot(WindowTarget::ColumnRemove);
        draw_button(context, palette, scene.style, remove, "", ButtonKind::Plain, ButtonState { hovered, pressed, disabled: false, small: false })?;
        draw_glyph_words(context, scene, (remove, true), (&CLOSE, scene.catalog.text(HISTORY_REMOVE)), palette.text_primary)?;
        hits.push((remove, WindowTarget::ColumnRemove));
        let place = across(remove.bottom + GAP, CONFIRM_BUTTON);
        let deletable = !scene.state.deletable_selected().is_empty();
        let (hovered, pressed) = scene.is_hot(WindowTarget::ColumnDelete);
        let state = ButtonState { hovered, pressed, disabled: !deletable, small: false };
        draw_button(context, palette, scene.style, place, scene.catalog.text(HISTORY_DELETE_FILES), ButtonKind::Critical, state)?;
        if deletable {
            hits.push((place, WindowTarget::ColumnDelete));
        }
    }
    // The plate answers nothing but keeps what lies under it from answering.
    hits.push((dock, WindowTarget::Sheet));
    drawn.hits.splice(0..0, hits);
    Ok(())
}

/// The confirm of Delete files for `files` files in a plate whose top and
/// sides are `place`'s: the question on up to two lines over its buttons.
fn draw_question(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    place: LogicalRect,
    files: usize,
    hits: &mut Vec<(LogicalRect, WindowTarget)>,
) -> Result<(), RenderError> {
    let inner = LogicalRect { left: place.left + CONFIRM_PADDING, right: place.right - CONFIRM_PADDING, ..place };
    let question = scene.catalog.count(HISTORY_RECYCLE_MANY, files, []);
    let lines = wrap(&|text: &str| context.measure_text(text, TextStyle::Caption).width, &question, inner.width());
    let shown = lines.len().min(2);
    let buttons_top = place.top + CONFIRM_PADDING + shown as f32 * QUESTION_LINE + GAP;
    let plate = LogicalRect { bottom: buttons_top + CONFIRM_BUTTON + CONFIRM_PADDING, ..place };
    draw_confirm_plate(context, scene, plate)?;
    let mut top = place.top + CONFIRM_PADDING;
    for line in lines.iter().take(2) {
        let bounds = LogicalRect { top, bottom: top + QUESTION_LINE, ..inner };
        context.draw_text(line, TextStyle::Caption, bounds, scene.palette.text_primary, TextAlignment::Leading)?;
        top += QUESTION_LINE;
    }
    let go = scene.catalog.text(HISTORY_RECYCLE_GO);
    draw_confirm_buttons(context, scene, (inner.left, buttons_top, inner.width()), go, hits)?;
    Ok(())
}
