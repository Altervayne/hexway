//! Drawing the history window's foot over everything but the menu: a chip
//! saying how many entries a removal took, with its Undo and a line along
//! its foot that drains as its time runs, and a notice of what was kept,
//! above it or in its place, over the part of the main area an open sheet
//! leaves when the window is wide enough not to dim under it. The chip
//! answers as itself, so the pointer resting on it holds the count, and
//! Undo as Undo.

// -- Crate Imports --
use super::WindowTarget;
use super::draw::{Drawn, Scene};
use super::layout::Frame;
use super::sheet::{needs_scrim, sheet_rect};
use super::toast::{CHIP_LEFT, CHIP_RIGHT, CHIP_WORDS_GAP, DRAIN, HistoryNotice, UNDO_HEIGHT, UNDO_PADDING, chip_rect};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::{control_plate, draw_focus_ring};
use crate::ui::copy::{HISTORY_NOT_DELETED, HISTORY_NOT_REMOVED, HISTORY_RECYCLED, HISTORY_REMOVED, HISTORY_TOAST_UNDO};

/// The corner of a chip in each style.
const CHIP_RADIUS: f32 = 8.0;
const CHIP_CUT: f32 = 6.0;

/// The words of `notice`.
pub(super) fn notice_words(catalog: &Catalog, notice: HistoryNotice) -> String {
    match notice {
        HistoryNotice::Recycled(files) => catalog.count(HISTORY_RECYCLED, files, []),
        HistoryNotice::NotDeleted(files) => catalog.count(HISTORY_NOT_DELETED, files, []),
        HistoryNotice::NotRemoved => catalog.text(HISTORY_NOT_REMOVED).to_owned(),
    }
}

/// Draw the foot's chips, and put what answers in front of all but the menu.
pub(super) fn draw_toast(context: &mut RenderContext<'_>, scene: &Scene<'_>, frame: &Frame, drawn: &mut Drawn) -> Result<(), RenderError> {
    let toast = scene.state.toast();
    let palette = scene.palette;
    // Beside an open sheet where the window leaves room, so it never covers the sheet's buttons.
    let area = match scene.state.sheet_key() {
        Some(_) if !needs_scrim(scene.size.width) => LogicalRect { right: sheet_rect(frame.main).left, ..frame.main },
        _ => frame.main,
    };
    let measure = |context: &RenderContext<'_>, text: &str| context.measure_text(text, TextStyle::Caption).width.ceil();
    let mut hits = Vec::new();
    let mut level = 0;
    if let Some((count, share)) = toast.removed {
        let words = scene.catalog.count(HISTORY_REMOVED, count, []);
        let undo = scene.catalog.text(HISTORY_TOAST_UNDO);
        let undo_width = measure(context, undo) + 2.0 * UNDO_PADDING;
        let chip = chip_rect(area, CHIP_LEFT + measure(context, &words) + CHIP_WORDS_GAP + undo_width + CHIP_RIGHT, 0);
        draw_chip(context, scene, chip)?;
        let undo_box = LogicalRect {
            left: chip.right - CHIP_RIGHT - undo_width,
            top: chip.top + (chip.height() - UNDO_HEIGHT) / 2.0,
            right: chip.right - CHIP_RIGHT,
            bottom: chip.top + (chip.height() + UNDO_HEIGHT) / 2.0,
        };
        let words_box = LogicalRect { left: chip.left + CHIP_LEFT, right: undo_box.left - CHIP_WORDS_GAP, ..chip };
        context.with_clip(words_box, |context| context.draw_text(&words, TextStyle::Caption, words_box, palette.text_primary, TextAlignment::Leading))?;
        let (hovered, pressed) = scene.is_hot(WindowTarget::Undo);
        let plate = if pressed { palette.surface_pressed } else if hovered { palette.plate_hover } else { palette.surface_control };
        context.fill_shape(&control_plate(scene.style, undo_box, 4.0), Fill::Solid(plate))?;
        context.draw_text(undo, TextStyle::Caption, undo_box, palette.text_primary, TextAlignment::Center)?;
        if scene.shows_focus(WindowTarget::Undo) {
            draw_focus_ring(context, palette, scene.style, undo_box, 4.0)?;
        }
        let drain = LogicalRect { top: chip.bottom - DRAIN, right: chip.left + chip.width() * share.clamp(0.0, 1.0), ..chip };
        context.with_clip(chip, |context| context.fill_rect(drain, palette.accent))?;
        hits.extend([(undo_box, WindowTarget::Undo), (chip, WindowTarget::Toast)]);
        level = 1;
    }
    for notice in &toast.notices {
        let words = notice_words(scene.catalog, *notice);
        let chip = chip_rect(area, 2.0 * CHIP_LEFT + measure(context, &words), level);
        draw_chip(context, scene, chip)?;
        let words_box = LogicalRect { left: chip.left + CHIP_LEFT, right: chip.right - CHIP_LEFT, ..chip };
        context.with_clip(words_box, |context| context.draw_text(&words, TextStyle::Caption, words_box, palette.text_primary, TextAlignment::Leading))?;
        hits.push((chip, WindowTarget::Toast));
        level += 1;
    }
    drawn.hits.splice(0..0, hits);
    Ok(())
}

/// A chip's plate at `bounds`.
fn draw_chip(context: &mut RenderContext<'_>, scene: &Scene<'_>, bounds: LogicalRect) -> Result<(), RenderError> {
    let shape = match scene.style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius: CHIP_RADIUS },
        BarStyle::Console => Shape::Chamfer { bounds, cut: CHIP_CUT },
    };
    context.fill_shape(&shape, Fill::Solid(scene.palette.plate_rest))?;
    context.outline_shape(&shape, scene.palette.stroke_subtle)
}
