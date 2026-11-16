//! Drawing the strip that replaces the top strip while two or more entries
//! are selected: how many are, Remove (a cross), Delete files in the
//! critical colour (dimmed when none of their files may go), and at the
//! right the link that selects none. In a window too narrow for all of it
//! the buttons narrow first, then Remove keeps only its cross, then the count
//! is cut. While Delete files asks, the strip is its confirm: how many files
//! go to the Recycle Bin, on two smaller lines when one does not fit, and
//! its two buttons at the right.

// -- Crate Imports --
use super::WindowTarget;
use super::confirm::Asked;
use super::draw::{Drawn, Scene};
use super::draw_confirm::{CONFIRM_BUTTON, confirm_buttons_width, draw_confirm_buttons};
use super::layout::Frame;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, ButtonState, centred_box, control_plate, draw_button, draw_focus_ring, wrap};
use crate::ui::copy::{HISTORY_DELETE_FILES, HISTORY_RECYCLE_GO, HISTORY_RECYCLE_MANY, HISTORY_REMOVE, HISTORY_SELECTED, HISTORY_SELECT_NONE};
use crate::ui::glyphs::glyph_edit::CLOSE;
use crate::ui::status::middle_trimmed;

/// The link's padding each side of its words.
pub(super) const LINK_PADDING: f32 = 8.0;
/// The room between the parts of the strip, and the glyph on Remove with
/// the room after it.
pub(super) const GAP: f32 = 8.0;
pub(super) const GLYPH: f32 = 14.0;
const GLYPH_GAP: f32 = 6.0;
/// A button's padding each side, roomy and narrow.
const PADDING: f32 = 12.0;
const NARROW_PADDING: f32 = 8.0;
/// The width of Remove when it keeps only its cross.
pub(in crate::ui) const BARE_REMOVE_WIDTH: f32 = 2.0 * NARROW_PADDING + GLYPH;
/// A line of the confirm's question when it takes two.
const QUESTION_LINE: f32 = 16.0;

/// The widths of Remove and Delete files whose words are `remove` and
/// `delete` wide, each way of narrowing them in turn: roomy, narrow, and
/// narrow with Remove keeping only its cross. Whether Remove keeps its words.
pub(super) fn strip_buttons(remove: f32, delete: f32) -> [(f32, f32, bool); 3] {
    let way = |padding: f32, words: bool| {
        let remove = padding + GLYPH + if words { GLYPH_GAP + remove + padding } else { padding };
        (remove.ceil(), (delete + 2.0 * padding).ceil(), words)
    };
    [way(PADDING, true), way(NARROW_PADDING, true), way(NARROW_PADDING, false)]
}

/// Draw the strip, recording what answers.
pub(super) fn draw_selection_strip(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    frame: &Frame,
    drawn: &mut Drawn,
) -> Result<(), RenderError> {
    let palette = scene.palette;
    context.fill_rect(frame.strip_rule(), scene.divider())?;
    if let Some(Asked::DeleteMany(keys)) = scene.state.confirm().map(|confirm| &confirm.asked) {
        return draw_bulk_confirm(context, scene, frame, keys.len(), drawn);
    }
    let measure = |context: &RenderContext<'_>, text: &str, style| context.measure_text(text, style).width.ceil();
    let words = scene.catalog.text(HISTORY_SELECT_NONE);
    let (count, link) = frame.selection_parts(measure(context, words, TextStyle::Caption) + LINK_PADDING * 2.0);
    let (remove_words, delete_words) = (scene.catalog.text(HISTORY_REMOVE), scene.catalog.text(HISTORY_DELETE_FILES));
    let total = scene.catalog.fill(HISTORY_SELECTED, [&scene.state.selection_len().to_string()]);
    let total_width = measure(context, &total, TextStyle::BodyStrong);
    let ways = strip_buttons(measure(context, remove_words, TextStyle::Caption), measure(context, delete_words, TextStyle::Caption));
    let room = link.left - GAP - count.left;
    let fits = |(remove, delete, _): &(f32, f32, bool)| total_width + GAP + remove + GAP + delete <= room;
    let (remove_width, delete_width, with_words) = ways.iter().copied().find(fits).unwrap_or(ways[2]);
    let total = middle_trimmed(&total, room - GAP - remove_width - GAP - delete_width, &|text: &str| measure(context, text, TextStyle::BodyStrong));
    context.draw_text(&total, TextStyle::BodyStrong, count, palette.text_primary, TextAlignment::Leading)?;
    let top = ((count.top + count.bottom - CONFIRM_BUTTON) / 2.0).round();
    let remove_left = count.left + measure(context, &total, TextStyle::BodyStrong) + GAP;
    let remove = LogicalRect { left: remove_left, top, right: remove_left + remove_width, bottom: top + CONFIRM_BUTTON };
    let (hovered, pressed) = scene.is_hot(WindowTarget::StripRemove);
    draw_button(context, palette, scene.style, remove, "", ButtonKind::Plain, ButtonState { hovered, pressed, disabled: false, small: false })?;
    let padding = if with_words { (remove_width - GLYPH - GLYPH_GAP - measure(context, remove_words, TextStyle::Caption)) / 2.0 } else { (remove_width - GLYPH) / 2.0 };
    let glyph_left = remove.left + padding;
    context.stroke_glyph(&CLOSE, centred_box(LogicalRect { left: glyph_left, right: glyph_left + GLYPH, ..remove }, GLYPH), palette.text_primary, scene.finish())?;
    if with_words {
        let words_box = LogicalRect { left: glyph_left + GLYPH + GLYPH_GAP, ..remove };
        context.draw_text(remove_words, TextStyle::Caption, words_box, palette.text_primary, TextAlignment::Leading)?;
    }
    let delete = LogicalRect { left: remove.right + GAP, right: remove.right + GAP + delete_width, ..remove };
    let deletable = !scene.state.deletable_selected().is_empty();
    let (hovered, pressed) = scene.is_hot(WindowTarget::StripDelete);
    let state = ButtonState { hovered, pressed, disabled: !deletable, small: false };
    draw_button(context, palette, scene.style, delete, delete_words, ButtonKind::Critical, state)?;
    let mut hits = vec![(remove, WindowTarget::StripRemove)];
    if deletable {
        hits.push((delete, WindowTarget::StripDelete));
    }
    let target = WindowTarget::SelectNone;
    let (hovered, pressed) = scene.is_hot(target);
    if hovered || pressed {
        let plate = if pressed { palette.surface_pressed } else { palette.surface_control };
        context.fill_shape(&control_plate(scene.style, link, 4.0), Fill::Solid(plate))?;
    }
    let ink = if hovered || pressed { palette.text_primary } else { palette.text_secondary };
    context.draw_text(words, TextStyle::Caption, link, ink, TextAlignment::Center)?;
    hits.push((link, target));
    for (bounds, target) in &hits {
        if scene.shows_focus(*target) {
            draw_focus_ring(context, palette, scene.style, *bounds, 6.0)?;
        }
    }
    drawn.hits.extend(hits);
    Ok(())
}

/// The strip as the confirm of Delete files: how many files go, and its
/// buttons at the right.
fn draw_bulk_confirm(context: &mut RenderContext<'_>, scene: &Scene<'_>, frame: &Frame, files: usize, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let (count, _) = frame.selection_parts(0.0);
    let go = scene.catalog.text(HISTORY_RECYCLE_GO);
    let question = scene.catalog.count(HISTORY_RECYCLE_MANY, files, []);
    let right = frame.strip.right - 12.0;
    let small = confirm_buttons_width(context, scene, go, false) > (right - count.left) / 2.0;
    let left = right - confirm_buttons_width(context, scene, go, small);
    let words = LogicalRect { right: left - GAP, ..count };
    if context.measure_text(&question, TextStyle::BodyStrong).width <= words.width() {
        context.draw_text(&question, TextStyle::BodyStrong, words, palette.text_primary, TextAlignment::Leading)?;
    } else {
        let lines = wrap(&|text: &str| context.measure_text(text, TextStyle::Caption).width, &question, words.width());
        let mut top = (words.top + words.bottom) / 2.0 - QUESTION_LINE;
        for line in lines.iter().take(2) {
            let place = LogicalRect { top, bottom: top + QUESTION_LINE, ..words };
            context.draw_text(line, TextStyle::Caption, place, palette.text_primary, TextAlignment::Leading)?;
            top += QUESTION_LINE;
        }
    }
    let top = ((count.top + count.bottom - CONFIRM_BUTTON) / 2.0).round();
    draw_confirm_buttons(context, scene, (left, top, right - left), go, &mut drawn.hits)?;
    Ok(())
}
