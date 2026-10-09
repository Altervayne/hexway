//! The text field: a 32 DIP well with its text, or a placeholder while it is
//! empty. Focused, it takes a one-pixel accent outline and a 2 DIP accent line
//! inside its bottom edge, the selection behind its text, and hands back where
//! the caret goes; text longer than the well shifts so the caret stays in
//! view. A refused value outlines it in the critical colour instead.

// -- Crate Imports --
use super::text_edit::TextEdit;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};

pub(in crate::ui) const FIELD_HEIGHT: f32 = 32.0;
const PADDING: f32 = 10.0;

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
}

/// Draw a field at `bounds`, returning the caret's rectangle while it is
/// being edited.
pub(in crate::ui) fn draw_text_field(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    look: &FieldLook<'_>,
) -> Result<Option<LogicalRect>, RenderError> {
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
    let inner = LogicalRect {
        left: bounds.left + PADDING + look.lead,
        right: bounds.right - PADDING,
        ..bounds
    };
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
    let text_width = context.measure_text(text, TextStyle::Body).width;
    let Some(edit) = look.editing else {
        let ink = if look.disabled {
            palette.text_disabled
        } else {
            palette.text_primary
        };
        context.draw_text(text, TextStyle::Body, inner, ink, TextAlignment::Leading)?;
        return Ok(None);
    };
    let caret_offset = context
        .measure_text(edit.before_caret(), TextStyle::Body)
        .width;
    let shift = (caret_offset - inner.width()).max(0.0).ceil();
    let laid = LogicalRect {
        left: inner.left - shift,
        right: inner.left - shift + text_width.ceil() + 2.0,
        ..inner
    };
    context.with_clip(inner, |context| {
        if edit.all_selected() {
            let selection = LogicalRect {
                left: laid.left,
                top: bounds.top + 7.0,
                right: laid.left + text_width.ceil(),
                bottom: bounds.bottom - 7.0,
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
    Ok(Some(LogicalRect {
        left: caret_left,
        top: bounds.top + 7.0,
        right: caret_left + 2.0,
        bottom: bounds.bottom - 7.0,
    }))
}
