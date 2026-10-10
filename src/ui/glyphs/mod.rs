//! The glyphs: the Hexway mark, drawn from shapes, and the stroked glyph set.

// Submodules.
pub(super) mod glyph_edit;
pub(super) mod glyph_set;
pub(super) mod glyph_settings;
pub(super) mod glyph_tools;
pub(super) mod glyph_tokens;
mod mark;
mod own_mark;

pub(super) use glyph_tools::action_glyph;
pub(super) use mark::{MarkLook, draw_mark, mark_hexagon, mark_width};
pub(super) use own_mark::draw_own_mark;
pub use own_mark::paint_own_icon;
