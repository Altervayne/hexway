//! The glyphs: the Hexway logo and its hinted rows, on its own and on the
//! Start button with the state it carries, the module programs' logos on the
//! same brackets, the stroked glyph set, the status
//! glyphs, and the spinner an icon on its way shows.

// Submodules.
pub(super) mod account_glyphs;
pub(super) mod battery_glyph;
pub(super) mod board_glyphs;
pub(super) mod editor_glyphs;
pub(super) mod glyph_edit;
pub(super) mod glyph_instruments;
pub(super) mod glyph_set;
pub(super) mod glyph_settings;
pub(super) mod glyph_tools;
pub(super) mod glyph_tokens;
pub(super) mod history_glyphs;
#[cfg(test)]
mod icon_file_tests;
#[cfg(test)]
mod icon_write_tests;
#[cfg(test)]
mod inflate_tests;
pub(super) mod link_glyphs;
mod loading;
mod logo;
#[cfg(test)]
mod logo_fill_tests;
mod logo_rows;
mod module_logo_draw;
#[cfg(test)]
mod module_logo_tests;
mod module_logos;
pub(super) mod network_glyphs;
pub(super) mod place_glyphs;
pub(super) mod shell_glyphs;
pub(super) mod side_glyphs;
mod own_logo;
#[cfg(test)]
mod retired_mark_tests;
#[cfg(test)]
mod row_raster_tests;
mod start_logo;
pub(super) mod status_glyphs;
pub(super) mod video_glyphs;
pub(super) mod window_glyphs;

pub(super) use glyph_tools::action_glyph;
pub(super) use loading::{LoadingBoxes, waits_for};
pub(super) use logo::{LOGO, draw_caption_logo, draw_listed_glyph, draw_logo, logo_stands_alone};
pub use module_logos::ModuleLogo;
pub(super) use module_logo_draw::draw_module_logo;
pub(super) use own_logo::draw_own_logo;
pub use own_logo::paint_own_icon;
pub use start_logo::LogoState;
pub(super) use start_logo::{LOGO_SIDE, draw_start_logo, draw_start_logo_glow, logo_slot_width};
