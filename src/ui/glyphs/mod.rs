//! The glyphs: the Hexway mark, drawn from shapes, and the stroked glyph set.

// Submodules.
pub(super) mod glyph_edit;
pub(super) mod glyph_set;
pub(super) mod glyph_tokens;
mod mark;

pub(super) use mark::{MarkLook, draw_mark, mark_hexagon, mark_width};
