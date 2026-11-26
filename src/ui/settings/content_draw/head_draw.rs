//! About's head: the logo in its square at the head's start, the version 16
//! DIP after it in the heading style, centred on the logo.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::glyphs::draw_logo;
use crate::ui::settings::SettingsView;
use crate::ui::settings::head_layout::HEAD_LOGO;

/// The gap between the logo and the version.
const VERSION_GAP: f32 = 16.0;
/// The heading style's line box.
const HEADING_LINE: f32 = 28.0;

impl SettingsView {
    /// Draw About's head in `bounds`, saying `version`.
    pub(in crate::ui) fn draw_head(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        version: &str,
    ) -> Result<(), RenderError> {
        let logo = LogicalRect {
            right: bounds.left + HEAD_LOGO,
            bottom: bounds.top + HEAD_LOGO,
            ..bounds
        };
        draw_logo(context, logo, &palette.logo, 1.0)?;
        let top = bounds.top + (HEAD_LOGO - HEADING_LINE) / 2.0;
        let line = LogicalRect {
            left: logo.right + VERSION_GAP,
            top,
            right: bounds.right,
            bottom: top + HEADING_LINE,
        };
        context.draw_text(version, TextStyle::Heading, line, palette.text_primary, TextAlignment::Leading)
    }
}
