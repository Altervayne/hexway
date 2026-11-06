//! The card of a Tools page: rows of a name, a field holding a code and a
//! button that copies it, under hairlines. A row shows its field as a well
//! only while the pointer or the focus is on it, or its text is refused; the
//! refused text takes the critical outline. The row's button dims when the
//! row has nothing to copy and shows the check just after a copy. The names
//! and the codes are the same in every language.

// -- Crate Imports --
use super::tool_layout::{COPY_INSET, COPY_SIDE, FIELD_HEIGHT, FIELD_INSET, FIELD_RIGHT_ROOM, NAME_INSET, row_height};
use super::window::{ConverterTarget, Drawn, ROW_LAYOUT, Scene};
use crate::config::BarStyle;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{FieldLayout, FieldLook, TextEdit, draw_text_field, field_text_box};
use crate::ui::glyphs::glyph_edit::CHECK;
use crate::ui::glyphs::glyph_tools::DUPLICATE;

/// The refusal's outline, thicker than the well's own.
const REFUSED_STROKE: f32 = 2.0;
/// The copy glyph's side.
const GLYPH_SIDE: f32 = 16.0;
/// A hairline between rows is inset this far from the card's sides.
const HAIRLINE_INSET: f32 = 12.0;

/// One row of a card.
pub(super) struct CodeRow<'a> {
    pub(super) name: &'a str,
    pub(super) edit: &'a TextEdit,
    pub(super) refused: bool,
    pub(super) copyable: bool,
}

/// Draw `rows` as a card at `card`, recording each field and each button that
/// answers.
pub(super) fn draw_card(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    card: LogicalRect,
    rows: &[CodeRow<'_>],
    drawn: &mut Drawn,
) -> Result<(), RenderError> {
    let palette = scene.palette;
    let step = row_height(scene.size.height);
    let edge = if scene.style == BarStyle::Premium { palette.stroke_subtle } else { palette.stroke_strong };
    context.fill_shape(&scene.shape(card), Fill::Solid(palette.surface_raised))?;
    context.outline_shape(&scene.shape(card), edge)?;
    for (at, row) in rows.iter().enumerate() {
        let top = card.top + at as f32 * step;
        let band = LogicalRect { top, bottom: top + step, ..card };
        if at > 0 {
            let line = LogicalRect { left: card.left + HAIRLINE_INSET, right: card.right - HAIRLINE_INSET, bottom: top + 1.0, ..band };
            context.fill_rect(line, palette.stroke_subtle)?;
        }
        let name = LogicalRect { left: card.left + NAME_INSET, right: card.left + FIELD_INSET, ..band };
        context.draw_text(row.name, TextStyle::Label, name, palette.text_tertiary, TextAlignment::Leading)?;
        let middle = (band.top + band.bottom) / 2.0;
        let on_row = scene.hover == Some(ConverterTarget::Row(at)) || scene.hover == Some(ConverterTarget::RowCopy(at));
        draw_field(context, scene, (at, row), (middle, card), (on_row, drawn))?;
        draw_copy(context, scene, (at, row), (middle, card), (on_row, drawn))?;
    }
    Ok(())
}

/// Row `at`'s field, centred on `middle`.
fn draw_field(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    (at, row): (usize, &CodeRow<'_>),
    (middle, card): (f32, LogicalRect),
    (on_row, drawn): (bool, &mut Drawn),
) -> Result<(), RenderError> {
    let palette = scene.palette;
    let bounds = LogicalRect {
        left: card.left + FIELD_INSET,
        top: middle - FIELD_HEIGHT / 2.0,
        right: card.right - FIELD_RIGHT_ROOM,
        bottom: middle + FIELD_HEIGHT / 2.0,
    };
    let target = ConverterTarget::Row(at);
    let focused = scene.focus == Some(target);
    let look = FieldLook {
        text: row.edit.text(),
        placeholder: "",
        editing: focused.then_some(row.edit),
        refused: row.refused,
        disabled: false,
        lead: 0.0,
        scroll: if focused { scene.scroll } else { 0.0 },
    };
    let inner = field_text_box(bounds, 0.0);
    let shown = if focused || on_row || row.refused {
        draw_text_field(context, palette, scene.style, bounds, &look)?
    } else {
        context.draw_text(row.edit.text(), TextStyle::Body, inner, palette.text_primary, TextAlignment::Leading)?;
        None
    };
    let layout = match shown {
        Some(shown) => {
            let layout = shown.layout.clone();
            drawn.caret = Some(shown);
            layout
        }
        None => FieldLayout::new(inner, inner.left, &context.caret_stops(row.edit.text(), TextStyle::Body)),
    };
    drawn.layouts[ROW_LAYOUT + at] = Some(layout);
    if row.refused {
        context.stroke_shape(&scene.shape(bounds), REFUSED_STROKE, palette.status_critical)?;
    }
    drawn.hits.push((bounds, target));
    Ok(())
}

/// Row `at`'s copy button, centred on `middle`.
fn draw_copy(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    (at, row): (usize, &CodeRow<'_>),
    (middle, card): (f32, LogicalRect),
    (on_row, drawn): (bool, &mut Drawn),
) -> Result<(), RenderError> {
    let palette = scene.palette;
    let bounds = LogicalRect {
        left: card.right - COPY_INSET - COPY_SIDE,
        top: middle - COPY_SIDE / 2.0,
        right: card.right - COPY_INSET,
        bottom: middle + COPY_SIDE / 2.0,
    };
    let target = ConverterTarget::RowCopy(at);
    let (hovered, pressed) = scene.is_hot(target);
    let copied = row.copyable && scene.copied && scene.state.copied_row == Some(at);
    let ink = match (row.copyable, copied) {
        (false, _) => palette.text_disabled,
        (_, true) => palette.accent,
        _ if hovered || pressed || on_row => palette.text_primary,
        _ => palette.text_tertiary,
    };
    if row.copyable && (hovered || pressed) {
        let fill = if pressed { palette.surface_pressed } else { palette.surface_control };
        context.fill_shape(&scene.shape(bounds), Fill::Solid(fill))?;
    }
    let glyph = LogicalRect {
        left: (bounds.left + bounds.right - GLYPH_SIDE) / 2.0,
        top: (bounds.top + bounds.bottom - GLYPH_SIDE) / 2.0,
        right: (bounds.left + bounds.right + GLYPH_SIDE) / 2.0,
        bottom: (bounds.top + bounds.bottom + GLYPH_SIDE) / 2.0,
    };
    context.stroke_glyph(if copied { &CHECK } else { &DUPLICATE }, glyph, ink, scene.finish())?;
    if row.copyable {
        drawn.hits.push((bounds, target));
    }
    Ok(())
}
