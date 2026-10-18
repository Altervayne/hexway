//! The glyphs: the Hexway mark, drawn from shapes, the logo, the stroked glyph
//! set, the status glyphs, and the spinner an icon on its way shows.

// Submodules.
pub(super) mod account_glyphs;
pub(super) mod battery_glyph;
pub(super) mod glyph_edit;
pub(super) mod glyph_set;
pub(super) mod glyph_settings;
pub(super) mod glyph_tools;
pub(super) mod glyph_tokens;
pub(super) mod link_glyphs;
mod loading;
mod logo;
mod mark;
pub(super) mod network_glyphs;
pub(super) mod shell_glyphs;
mod own_mark;
pub(super) mod status_glyphs;

pub(super) use glyph_tools::action_glyph;
pub(super) use loading::{LoadingBoxes, waits_for};
pub use logo::{caption_logo_pixels, logo_image_key};
pub(super) use logo::{draw_caption_logo, draw_logo};
pub use mark::MarkState;
pub(super) use mark::{MarkLook, draw_mark, draw_mark_carrying, mark_hexagon, mark_width};
pub(super) use own_mark::draw_own_mark;
pub use own_mark::paint_own_icon;
