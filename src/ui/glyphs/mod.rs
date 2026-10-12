//! The glyphs: the Hexway mark, drawn from shapes, the stroked glyph set, and
//! the spinner an icon on its way shows.

// Submodules.
pub(super) mod glyph_edit;
pub(super) mod glyph_set;
pub(super) mod glyph_settings;
pub(super) mod glyph_tools;
pub(super) mod glyph_tokens;
mod loading;
mod mark;
mod own_mark;
pub(super) mod status_glyphs;

pub(super) use glyph_tools::action_glyph;
pub(super) use loading::{LoadingBoxes, waits_for};
pub(super) use mark::{MarkLook, draw_mark, mark_hexagon, mark_width};
pub(super) use own_mark::draw_own_mark;
pub use own_mark::paint_own_icon;
