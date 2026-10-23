//! The glyphs: the Hexway logo, on its own and on the Start button with the
//! state it carries, the stroked glyph set, the status glyphs, and the
//! spinner an icon on its way shows.

// Submodules.
pub(super) mod account_glyphs;
pub(super) mod battery_glyph;
pub(super) mod glyph_edit;
pub(super) mod glyph_set;
pub(super) mod glyph_settings;
pub(super) mod glyph_tools;
pub(super) mod glyph_tokens;
#[cfg(test)]
mod icon_file_tests;
#[cfg(test)]
mod inflate_tests;
pub(super) mod link_glyphs;
mod loading;
mod logo;
#[cfg(test)]
mod logo_fill_tests;
pub(super) mod network_glyphs;
pub(super) mod shell_glyphs;
mod own_logo;
#[cfg(test)]
mod retired_mark_tests;
mod start_logo;
pub(super) mod status_glyphs;

pub(super) use glyph_tools::action_glyph;
pub(super) use loading::{LoadingBoxes, waits_for};
pub use logo::{caption_logo_pixels, logo_image_key};
pub(super) use logo::{LOGO, draw_caption_logo, draw_logo};
pub(super) use own_logo::draw_own_logo;
pub use own_logo::paint_own_icon;
pub use start_logo::LogoState;
pub(super) use start_logo::{draw_start_logo, draw_start_logo_glow, logo_slot_width};
