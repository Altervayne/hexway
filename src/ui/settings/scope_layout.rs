//! The band over the selected screen's rows on the Screens page, laid out:
//! its words name the screen they set up, and the monitor's own name when
//! Windows gives one, wrapped short of its action back to the map.

// -- Crate Imports --
use super::copy;
use super::layout::{BANNER_LINE, Block, ContentLayout, LayoutInput, rect};
use crate::render::TextStyle;
use crate::ui::controls::wrap;

/// Where the scope band's words begin, past its glyph, and the inset at its
/// right end, before its action.
pub(in crate::ui) const SCOPE_TEXT_LEFT: f32 = 36.0;
pub(in crate::ui) const SCOPE_INSET: f32 = 12.0;
/// The gap between the scope band's words and its action.
pub(in crate::ui) const SCOPE_ACTION_GAP: f32 = 16.0;

/// The scope band at `top`: its words, naming the selected screen and the
/// monitor's own name when Windows gives one, wrapped short of its action.
/// Returns its bottom.
pub(in crate::ui) fn lay_out_scope(layout: &mut ContentLayout, input: &LayoutInput<'_>, top: f32) -> f32 {
    let caption = |text: &str| (input.measure)(text, TextStyle::Caption);
    let action = caption(input.catalog.text(copy::SCOPE_CHANGE)).ceil();
    let room = input.column_width - SCOPE_TEXT_LEFT - SCOPE_ACTION_GAP - action - SCOPE_INSET;
    let lines = wrap(&caption, &scope_words(input), room.max(80.0));
    let height = (16.0 + lines.len() as f32 * BANNER_LINE).max(40.0);
    let left = input.column_left;
    layout.blocks.push(Block::Scope {
        bounds: rect(left, top, left + input.column_width, top + height),
        lines,
    });
    top + height
}

/// What the scope band says for the selected screen.
fn scope_words(input: &LayoutInput<'_>) -> String {
    let catalog = input.catalog;
    let Some(line) = input.model.screens.get(input.screen) else {
        return String::new();
    };
    let number = line.number.to_string();
    match line
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        Some(name) => catalog.fill(copy::SCOPE_THIS_SCREEN_NAMED, [&number, name]),
        None => catalog.fill(copy::SCOPE_THIS_SCREEN, [&number]),
    }
}
