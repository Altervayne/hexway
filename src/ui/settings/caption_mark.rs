//! The mark at the left of a fixed window's caption: a stroked glyph in the
//! accent, or a logo drawn in the palette's logo inks (a module's, or
//! Hexway's own), in the 20 DIP box the glyph takes.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Glyph, GlyphFinish, LogicalRect, RenderContext};
use crate::ui::ModuleLogo;
use crate::ui::glyphs::{draw_module_logo, draw_own_logo};

/// The box a caption's mark fills.
const MARK_BOX: LogicalRect = LogicalRect { left: 16.0, top: 10.0, right: 36.0, bottom: 30.0 };

/// What a fixed window's caption wears before its name.
#[derive(Clone, Copy)]
pub(super) enum CaptionMark<'a> {
    /// A stroked glyph in the accent.
    Glyph(&'a Glyph),
    /// A module program's logo.
    Module(ModuleLogo),
    /// Hexway's own logo.
    Hexway,
}

impl CaptionMark<'_> {
    /// The logo of the program hosting a window: the module's, or Hexway's
    /// when none does.
    pub(super) fn of_host(host: Option<ModuleLogo>) -> CaptionMark<'static> {
        host.map_or(CaptionMark::Hexway, CaptionMark::Module)
    }

    /// Draw the mark in its box.
    pub(super) fn draw(self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        match self {
            CaptionMark::Glyph(glyph) => context.stroke_glyph(glyph, MARK_BOX, palette.accent, GlyphFinish::Round),
            CaptionMark::Module(logo) => draw_module_logo(context, MARK_BOX, logo, &palette.logo, 1.0),
            CaptionMark::Hexway => draw_own_logo(context, MARK_BOX, &palette.logo, 1.0),
        }
    }
}
