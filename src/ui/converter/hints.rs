//! The key hints at the window's foot: each key of the window's table that
//! has a hint as a keycap and the word for what it does, in the table's
//! order. An item that would run past the column is left out, with every
//! item after it.

// -- Crate Imports --
use super::keys::{KEYS, keycap_text};
use super::page::{HINT_GAP, hints_rect};
use super::window::Scene;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{draw_keycap, keycap_width};

/// Between a keycap and its word.
const CAP_GAP: f32 = 5.0;

pub(super) fn draw_hints(context: &mut RenderContext<'_>, scene: &Scene<'_>) -> Result<(), RenderError> {
    let row = hints_rect(scene.size.height);
    let middle = (row.top + row.bottom) / 2.0;
    let mut left = row.left;
    for (entry, hint) in KEYS.iter().filter_map(|entry| Some((entry, entry.hint?))) {
        let cap = keycap_text(entry, scene.catalog);
        let word = scene.catalog.text(hint);
        let cap_width = keycap_width(context.measure_text(&cap, TextStyle::Label).width);
        let word_width = context.measure_text(word, TextStyle::Label).width.ceil();
        let right = left + cap_width + CAP_GAP + word_width;
        if right > row.right {
            break;
        }
        let drawn = draw_keycap(context, scene.palette, scene.style, &cap, left, middle, false)?;
        let text = LogicalRect { left: drawn.right + CAP_GAP, right: drawn.right + CAP_GAP + word_width, ..row };
        context.draw_text(word, TextStyle::Label, text, scene.palette.text_tertiary, TextAlignment::Leading)?;
        left = text.right + HINT_GAP;
    }
    Ok(())
}
