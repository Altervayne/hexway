//! Drawing the detail sheet of the selected entry: its preview well (the
//! picture at its own device size, or the kind's glyph with the value or the
//! note under it), its name, a line for each fact, and the buttons that act
//! on it (`draw_sheet_act`). Under them Remove from history (a cross) runs
//! across the sheet, and a file that may go has the Delete file link (the
//! bin, in the critical colour), which opens its confirm in its place. At the
//! top the Close cell puts the sheet away. In a window wide enough the sheet
//! is the frame's docked column, a hairline between it and the list; in a
//! narrower one it lies over the list, which it dims, and a click on the
//! dimmed part puts it away too. With two or more entries selected the
//! docked column is theirs (`draw_sheet_many`).

// -- Crate Imports --
use super::WindowTarget;
use super::confirm::Asked;
use super::draw::{Drawn, Scene};
use super::draw_confirm::{draw_confirm_buttons, draw_confirm_plate};
use super::draw_grid::draw_picture_well;
use super::draw_sheet_act::{PAIR_GLYPH, draw_act, draw_chevron};
use super::draw_sheet_many::draw_selected_column;
use super::layout::Frame;
use super::menu::Acts;
use super::model::{Fact, HistoryKind, WindowItem};
use super::sheet::{CONFIRM_PADDING, LABEL_GAP, LABEL_WIDTH, QUESTION_HEIGHT, SheetBoxes, fact_label, sheet_boxes, sheet_rect, split_lead};
use crate::calendar::CivilDate;
use crate::render::{Color, Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, ButtonState, centred_box, control_plate, draw_button};
use crate::ui::copy::{
    HISTORY_DELETE_FILE, HISTORY_FACT_DATE, HISTORY_FACT_EDITED, HISTORY_RECYCLE_GO, HISTORY_RECYCLE_QUESTION, HISTORY_REMOVE_FROM_HISTORY, HISTORY_TEXT_NOT_KEPT,
    HISTORY_TEXT_TOO_LONG, clock_time,
};
use crate::ui::glyphs::glyph_edit::{CLOSE, LETTERS};
use crate::ui::glyphs::glyph_instruments::RULER;
use crate::ui::glyphs::glyph_tools::BIN;
use crate::ui::status::{middle_trimmed, short_date};

/// The alpha of the dimming under the sheet.
const SCRIM_ALPHA: f32 = 0.55;
/// The glyph of a picture's preview while it has no picture, and of the kinds
/// that have none.
const PICTURE_GLYPH: f32 = 32.0;
const KIND_GLYPH: f32 = 40.0;
/// The Close cell's glyph.
const CLOSE_GLYPH: f32 = 10.0;
/// The Delete file link's padding each side, and the room after its glyph.
const LINK_PADDING: f32 = 6.0;
const LINK_GAP: f32 = 4.0;

/// Draw the sheet of the entry it is on, if it is on one, with its dimming
/// and what answers; else the column of a selection of several.
pub(super) fn draw_sheet(context: &mut RenderContext<'_>, scene: &Scene<'_>, frame: &Frame, drawn: &mut Drawn) -> Result<(), RenderError> {
    let Some(item) = scene.state.sheet() else {
        return draw_selected_column(context, scene, frame, drawn);
    };
    let (palette, key) = (scene.palette, item.row.key);
    // Docked, the frame holds its column; else it lies over the list and dims it.
    let dimmed = frame.dock.is_none();
    if dimmed {
        context.fill_rect(frame.main, palette.surface_base.with_alpha(SCRIM_ALPHA))?;
    }
    let sheet = frame.dock.unwrap_or_else(|| sheet_rect(frame.main));
    context.fill_rect(sheet, palette.surface_raised)?;
    let edge = context.dpi_scale().device_pixel();
    let rule = frame.dock_rule().unwrap_or(LogicalRect { right: sheet.left + edge, ..sheet });
    context.fill_rect(rule, scene.divider())?;
    let acts = Acts::of(&item.row);
    let (lead, pair) = acts.lead_and_pair();
    let split = acts.split_open();
    let lines = fact_lines(scene, item);
    let asking = item.deletable && scene.state.confirm().is_some_and(|confirm| confirm.asked == Asked::Delete(key));
    let boxes = sheet_boxes(sheet, lines.len(), (lead.is_some(), pair.len()), item.deletable.then_some(asking));
    // A preview a short window shrank is cut to its height; one shrunk to nothing is left out.
    if boxes.preview.height() >= 1.0 {
        context.with_clip(boxes.preview, |context| draw_preview(context, scene, boxes.preview, item))?;
    }
    let name = scene.state.trimmed_title(key, &item.row.title, boxes.name.width(), &|text| context.measure_text(text, TextStyle::BodyStrong).width);
    context.draw_text(&name, TextStyle::BodyStrong, boxes.name, palette.text_primary, TextAlignment::Leading)?;
    for ((label, value), line) in lines.iter().zip(&boxes.facts) {
        let value_left = line.left + LABEL_WIDTH + LABEL_GAP;
        let room = line.right - value_left;
        let value = middle_trimmed(value, room, &|text| context.measure_text(text, TextStyle::Caption).width);
        context.draw_text(label, TextStyle::Caption, LogicalRect { right: line.left + LABEL_WIDTH, ..*line }, palette.text_tertiary, TextAlignment::Leading)?;
        context.draw_text(&value, TextStyle::Caption, LogicalRect { left: value_left, ..*line }, palette.text_primary, TextAlignment::Leading)?;
    }
    let mut hits = Vec::new();
    let buttons = lead.map(|action| (action, true)).into_iter().chain(pair.into_iter().map(|action| (action, false)));
    // A still's Edit shares its button with the chevron that opens Open's menu.
    let halves = boxes.lead.map(|lead| if split.is_some() { split_lead(lead) } else { (lead, lead) });
    for ((action, is_lead), bounds) in buttons.zip(halves.map(|halves| halves.0).iter().chain(&boxes.pair)) {
        let live = draw_act(context, scene, *bounds, (action, is_lead), key)?;
        if live {
            hits.push((*bounds, WindowTarget::SheetAct(action.act)));
        }
    }
    if let (Some(open), Some((_, more))) = (split, halves) {
        if draw_chevron(context, scene, more, open.enabled)? {
            hits.push((more, WindowTarget::SheetMore));
        }
    }
    let mut removal = Vec::new();
    context.with_clip(sheet, |context| draw_removal(context, scene, (&boxes, item.deletable, asking), &mut removal))?;
    // What runs past the sheet's foot in a short window answers only where it shows.
    hits.extend(removal.into_iter().filter_map(|(bounds, target)| {
        let shown = LogicalRect { bottom: bounds.bottom.min(sheet.bottom), ..bounds };
        (shown.bottom > shown.top).then_some((shown, target))
    }));
    draw_close(context, scene, boxes.close)?;
    hits.push((boxes.close, WindowTarget::SheetClose));
    hits.push((sheet, WindowTarget::Sheet));
    if dimmed {
        hits.push((frame.main, WindowTarget::Scrim));
    }
    drawn.hits.splice(0..0, hits);
    Ok(())
}

/// The Close cell at `bounds`: a cross, with a plate under it while the
/// pointer is on it.
fn draw_close(context: &mut RenderContext<'_>, scene: &Scene<'_>, bounds: LogicalRect) -> Result<(), RenderError> {
    let palette = scene.palette;
    let (hovered, pressed) = scene.is_hot(WindowTarget::SheetClose);
    if hovered || pressed {
        let plate = if pressed { palette.surface_pressed } else { palette.surface_control };
        context.fill_shape(&control_plate(scene.style, bounds, 4.0), Fill::Solid(plate))?;
    }
    let ink = if hovered || pressed { palette.text_primary } else { palette.text_tertiary };
    context.stroke_glyph(&CLOSE, centred_box(bounds, CLOSE_GLYPH), ink, scene.finish())
}

/// Remove from history across the sheet, and under it the Delete file link
/// of a file that may go, or its confirm while `asking`.
fn draw_removal(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    (boxes, deletable, asking): (&SheetBoxes, bool, bool),
    hits: &mut Vec<(LogicalRect, WindowTarget)>,
) -> Result<(), RenderError> {
    let palette = scene.palette;
    let (hovered, pressed) = scene.is_hot(WindowTarget::SheetRemove);
    let state = ButtonState { hovered, pressed, disabled: false, small: false };
    draw_button(context, palette, scene.style, boxes.remove, "", ButtonKind::Plain, state)?;
    let words = scene.catalog.text(HISTORY_REMOVE_FROM_HISTORY);
    draw_glyph_words(context, scene, (boxes.remove, true), (&CLOSE, words), palette.text_primary)?;
    hits.push((boxes.remove, WindowTarget::SheetRemove));
    if !deletable {
        return Ok(());
    }
    let place = boxes.delete;
    if asking {
        draw_confirm_plate(context, scene, place)?;
        let inner = LogicalRect {
            left: place.left + CONFIRM_PADDING,
            top: place.top + CONFIRM_PADDING,
            right: place.right - CONFIRM_PADDING,
            bottom: place.top + CONFIRM_PADDING + QUESTION_HEIGHT,
        };
        let question = scene.catalog.text(HISTORY_RECYCLE_QUESTION);
        context.draw_text(question, TextStyle::BodyStrong, inner, palette.text_primary, TextAlignment::Leading)?;
        let go = scene.catalog.text(HISTORY_RECYCLE_GO);
        draw_confirm_buttons(context, scene, (inner.left, inner.bottom + 8.0, inner.width()), go, hits)?;
        return Ok(());
    }
    let words = scene.catalog.text(HISTORY_DELETE_FILE);
    let width = LINK_PADDING * 2.0 + PAIR_GLYPH + LINK_GAP + context.measure_text(words, TextStyle::Caption).width.ceil();
    let link = LogicalRect { right: (place.left + width).min(place.right), ..place };
    let (hovered, pressed) = scene.is_hot(WindowTarget::SheetDelete);
    if hovered || pressed {
        let plate = if pressed { palette.surface_pressed } else { palette.surface_control };
        context.fill_shape(&control_plate(scene.style, link, 4.0), Fill::Solid(plate))?;
    }
    draw_glyph_words(context, scene, (link, false), (&BIN, words), palette.status_critical)?;
    hits.push((link, WindowTarget::SheetDelete));
    Ok(())
}

/// A glyph of 14 and `words` in `bounds`, centred or from its left padding.
pub(super) fn draw_glyph_words(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    (bounds, centred): (LogicalRect, bool),
    (glyph, words): (&Glyph, &str),
    ink: Color,
) -> Result<(), RenderError> {
    let room = bounds.width() - 2.0 * LINK_PADDING - PAIR_GLYPH - LINK_GAP;
    let text = middle_trimmed(words, room, &|text: &str| context.measure_text(text, TextStyle::Caption).width.ceil());
    let total = PAIR_GLYPH + LINK_GAP + context.measure_text(&text, TextStyle::Caption).width.ceil();
    let left = if centred { (bounds.left + bounds.right - total) / 2.0 } else { bounds.left + LINK_PADDING };
    let place = centred_box(LogicalRect { left, right: left + PAIR_GLYPH, ..bounds }, PAIR_GLYPH);
    context.stroke_glyph(glyph, place, ink, scene.finish())?;
    let words_box = LogicalRect { left: left + PAIR_GLYPH + LINK_GAP, right: bounds.right, ..bounds };
    context.draw_text(&text, TextStyle::Caption, words_box, ink, TextAlignment::Leading)
}

/// The sheet's lines as words: each fact's label and value, the date written.
fn fact_lines(scene: &Scene<'_>, item: &WindowItem) -> Vec<(String, String)> {
    let catalog = scene.catalog;
    item.facts
        .iter()
        .filter_map(|fact| match fact {
            Fact::Row(label, value) => Some((catalog.text(fact_label(*label)).to_owned(), value.clone())),
            Fact::Taken => Some((catalog.text(HISTORY_FACT_DATE).to_owned(), date_text(scene, item.day, item.at))),
            Fact::Edited { day, at } => Some((catalog.text(HISTORY_FACT_EDITED).to_owned(), date_text(scene, *day, *at))),
            Fact::TextNotKept | Fact::TextTooLong => None,
        })
        .collect()
}

/// A day and time, as the sheet writes them.
fn date_text(scene: &Scene<'_>, day: Option<CivilDate>, at: Option<(u8, u8)>) -> String {
    let day = day.map(|day| format!("{} {}", short_date(scene.catalog, day), day.year));
    let time = at.map(clock_time);
    match (day, time) {
        (Some(day), Some(time)) => format!("{day} {time}"),
        (Some(only), None) | (None, Some(only)) => only,
        (None, None) => String::new(),
    }
}

/// The preview well: a picture entry's picture, or the glyph of the kind with
/// what the entry says under it.
fn draw_preview(context: &mut RenderContext<'_>, scene: &Scene<'_>, well: LogicalRect, item: &WindowItem) -> Result<(), RenderError> {
    let palette = scene.palette;
    if matches!(item.kind, HistoryKind::Screenshot | HistoryKind::Recording) {
        let key = item.row.key;
        let thumb = scene.state.preview.filter(|(held, _)| *held == key).map_or(item.row.thumb, |(_, thumb)| thumb);
        return draw_picture_well(context, scene, well, (item, thumb), PICTURE_GLYPH);
    }
    let shape = control_plate(scene.style, well, 4.0);
    context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
    context.outline_shape(&shape, palette.stroke_subtle)?;
    let glyph = if item.kind == HistoryKind::Text { &LETTERS } else { &RULER };
    let top = well.top + (well.height() - KIND_GLYPH - 8.0 - 24.0) / 2.0;
    let glyph_box = LogicalRect { top, bottom: top + KIND_GLYPH, ..well };
    context.stroke_glyph(glyph, centred_box(glyph_box, KIND_GLYPH), palette.text_secondary, scene.finish())?;
    let under = LogicalRect { left: well.left + 8.0, top: glyph_box.bottom + 8.0, right: well.right - 8.0, bottom: glyph_box.bottom + 8.0 + 24.0 };
    context.with_clip(under, |context| match item.kind {
        HistoryKind::Measure => context.draw_text(&item.row.title, TextStyle::Heading, under, palette.text_primary, TextAlignment::Center),
        _ if item.facts.contains(&Fact::TextNotKept) => {
            context.draw_text(scene.catalog.text(HISTORY_TEXT_NOT_KEPT), TextStyle::Caption, under, palette.text_tertiary, TextAlignment::Center)
        }
        _ if item.facts.contains(&Fact::TextTooLong) => {
            context.draw_text(scene.catalog.text(HISTORY_TEXT_TOO_LONG), TextStyle::Caption, under, palette.text_tertiary, TextAlignment::Center)
        }
        _ => Ok(()),
    })
}
