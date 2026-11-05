//! The text field: a 32 DIP well with its text, or a placeholder while it is
//! empty. Focused, it takes a one-pixel accent outline and a 2 DIP accent line
//! inside its bottom edge, the selection behind its text, and hands back where
//! the caret goes and where each character fell; text longer than the well
//! slides only as far as keeps the caret in view. A refused value outlines it
//! in the critical colour instead.

// -- Crate Imports --
use super::text_edit::TextEdit;
use super::text_pointer::{FieldLayout, slid};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};

pub(in crate::ui) const FIELD_HEIGHT: f32 = 32.0;
const PADDING: f32 = 10.0;
/// How far inside a well's top and bottom the caret and the selection end; a
/// well taller than the standard one centres them at the standard height.
const CARET_INSET: f32 = 7.0;

/// How one field draws.
pub(in crate::ui) struct FieldLook<'a> {
    /// The text at rest, when the field is not being edited.
    pub(in crate::ui) text: &'a str,
    pub(in crate::ui) placeholder: &'a str,
    /// The text being edited, when the field has the focus.
    pub(in crate::ui) editing: Option<&'a TextEdit>,
    pub(in crate::ui) refused: bool,
    pub(in crate::ui) disabled: bool,
    /// Room before the text, for a glyph inside the well.
    pub(in crate::ui) lead: f32,
    /// How far the text being edited was slid at the last frame.
    pub(in crate::ui) scroll: f32,
}

/// A field being edited as it was drawn: its caret, and where its text fell,
/// for the pointer.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct FieldShown {
    pub(in crate::ui) caret: LogicalRect,
    pub(in crate::ui) layout: FieldLayout,
}

/// Draw a field at `bounds`, returning its caret and text layout while it is
/// being edited.
pub(in crate::ui) fn draw_text_field(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    look: &FieldLook<'_>,
) -> Result<Option<FieldShown>, RenderError> {
    draw_text_field_ending(context, palette, style, bounds, bounds.right - PADDING, look)
}

/// `draw_text_field` with the text, and the caret with it, ending at
/// `text_right` rather than at the well's padding, for a field with a button
/// inside its right end.
pub(in crate::ui) fn draw_text_field_ending(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    text_right: f32,
    look: &FieldLook<'_>,
) -> Result<Option<FieldShown>, RenderError> {
    let shape = match style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds,
            radius: 6.0,
        },
        BarStyle::Console => Shape::Rect(bounds),
    };
    let (fill, outline) = if look.disabled {
        (palette.surface_raised, palette.stroke_subtle)
    } else if look.refused {
        (palette.surface_control, palette.status_critical)
    } else if look.editing.is_some() {
        (palette.surface_control, palette.accent)
    } else {
        (palette.surface_control, palette.stroke_subtle)
    };
    context.fill_shape(&shape, Fill::Solid(fill))?;
    context.outline_shape(&shape, outline)?;
    if look.editing.is_some() && !look.refused {
        context.fill_rect(
            LogicalRect {
                left: bounds.left + 4.0,
                top: bounds.bottom - 2.0,
                right: bounds.right - 4.0,
                bottom: bounds.bottom,
            },
            palette.accent,
        )?;
    }
    let inner = LogicalRect { right: text_right, ..field_text_box(bounds, look.lead) };
    let inset = CARET_INSET + ((bounds.height() - FIELD_HEIGHT) / 2.0).max(0.0);
    let text = look.editing.map_or(look.text, TextEdit::text);
    if text.is_empty() && (look.editing.is_none() || !look.placeholder.is_empty()) {
        context.draw_text(
            look.placeholder,
            TextStyle::Body,
            inner,
            palette.text_tertiary,
            TextAlignment::Leading,
        )?;
    }
    let Some(edit) = look.editing else {
        let ink = if look.disabled {
            palette.text_disabled
        } else {
            palette.text_primary
        };
        context.draw_text(text, TextStyle::Body, inner, ink, TextAlignment::Leading)?;
        return Ok(None);
    };
    let stops = context.caret_stops(text, TextStyle::Body);
    let text_width = stops.last().copied().unwrap_or_default();
    let caret_offset = stops.get(edit.caret()).copied().unwrap_or(text_width);
    let shift = slid(look.scroll, caret_offset, text_width, inner.width());
    let laid = LogicalRect {
        left: inner.left - shift,
        right: inner.left - shift + text_width.ceil() + 2.0,
        ..inner
    };
    let layout = FieldLayout::new(inner, laid.left, &stops);
    context.with_clip(inner, |context| {
        if let Some((start, end)) = edit.selection() {
            let selection = LogicalRect {
                left: layout.stop(start),
                top: bounds.top + inset,
                right: layout.stop(end),
                bottom: bounds.bottom - inset,
            };
            context.fill_rect(selection, palette.text_selection)?;
        }
        context.draw_text(
            text,
            TextStyle::Body,
            laid,
            palette.text_primary,
            TextAlignment::Leading,
        )
    })?;
    let caret_left = (laid.left + caret_offset).round();
    Ok(Some(FieldShown {
        caret: LogicalRect {
            left: caret_left,
            top: bounds.top + inset,
            right: caret_left + 2.0,
            bottom: bounds.bottom - inset,
        },
        layout,
    }))
}

/// Where a well at `bounds` shows its text, `lead` after its padding.
pub(in crate::ui) fn field_text_box(bounds: LogicalRect, lead: f32) -> LogicalRect {
    LogicalRect {
        left: bounds.left + PADDING + lead,
        right: bounds.right - PADDING,
        ..bounds
    }
}
