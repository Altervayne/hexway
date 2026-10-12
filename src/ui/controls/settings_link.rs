//! The row that opens one of Windows' own pages where Hexway shows a state
//! it cannot set: never a toggle's look, no fill and no state colour, its
//! label (over its value, on two lines), and at its end what it does,
//! "Opens Settings", in full before the external glyph. The words trim
//! before the note does; the glyph before the label is the caller's.

// -- Crate Imports --
use super::icon_button::{PressLook, centred_box, draw_press_plate};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::glyphs::glyph_edit::EXTERNAL;

/// Where a row's words start, from its start, and how far its external
/// glyph and the gap before it keep from its end.
const LINK_WORDS: f32 = 36.0;
const EXTERNAL_END: f32 = 22.0;
const NOTE_GAP: f32 = 6.0;

/// Draw a row in `row`: `label`, over `value` when given, and `note` at
/// its end before the external glyph.
pub(in crate::ui) fn draw_settings_link(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    row: LogicalRect,
    (label, value, note): (&str, Option<&str>, &str),
    look: PressLook,
) -> Result<(), RenderError> {
    draw_press_plate(context, palette, style, row, look)?;
    let external = LogicalRect {
        left: row.right - EXTERNAL_END,
        right: row.right - EXTERNAL_END + 14.0,
        ..centred_box(row, 14.0)
    };
    let finish = match style {
        BarStyle::Premium => GlyphFinish::Round,
        BarStyle::Console => GlyphFinish::Square,
    };
    context.stroke_glyph(&EXTERNAL, external, palette.text_tertiary, finish)?;
    let note_right = external.left - NOTE_GAP;
    let note_width = context.measure_text(note, TextStyle::Caption).width.ceil();
    let middle = (row.top + row.bottom) / 2.0;
    let note_box = LogicalRect {
        left: note_right - note_width,
        top: middle - 8.0,
        right: note_right,
        bottom: middle + 8.0,
    };
    context.draw_text(note, TextStyle::Caption, note_box, palette.text_tertiary, TextAlignment::Trailing)?;
    let words = |top: f32, height: f32| LogicalRect {
        left: row.left + LINK_WORDS,
        top,
        right: note_box.left - 8.0,
        bottom: top + height,
    };
    match value {
        Some(value) => {
            context.draw_text(label, TextStyle::Body, words(row.top + 6.0, 20.0), palette.text_primary, TextAlignment::Leading)?;
            context.draw_text(value, TextStyle::Caption, words(row.top + 26.0, 16.0), palette.text_secondary, TextAlignment::Leading)
        }
        None => context.draw_text(label, TextStyle::Body, words(middle - 10.0, 20.0), palette.text_primary, TextAlignment::Leading),
    }
}
