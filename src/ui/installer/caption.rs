//! The installer window's caption, as the settings window draws its own: the
//! mark, the window's name, Minimize and Close (it neither maximizes nor
//! resizes), and a hairline along its foot. An inactive window dims its
//! words and glyphs.

// -- Crate Imports --
use super::target::Target;
use super::{INSTALLER_CAPTION_HEIGHT, InstallerView};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{CaptionButtonState, CaptionGlyph, draw_caption_button};
use crate::ui::glyphs::{MarkLook, draw_mark};

/// A caption cell's width.
const CELL_WIDTH: f32 = 46.0;

/// Where the mark's centre sits, and where the name starts.
const MARK_CENTRE_X: f32 = 20.0;
const TITLE_LEFT: f32 = 42.0;

/// Minimize's and Close's cells in a window `width` wide.
pub(super) fn caption_cells(width: f32) -> [LogicalRect; 2] {
    let cell = |left: f32| LogicalRect { left, top: 0.0, right: left + CELL_WIDTH, bottom: INSTALLER_CAPTION_HEIGHT };
    [cell(width - CELL_WIDTH * 2.0), cell(width - CELL_WIDTH)]
}

impl InstallerView {
    /// Draw the caption, recording its buttons.
    pub(super) fn draw_caption(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let bounds = LogicalRect { bottom: INSTALLER_CAPTION_HEIGHT, ..self.bounds() };
        context.fill_rect(bounds, palette.surface_base)?;
        let center = LogicalPoint { x: MARK_CENTRE_X, y: INSTALLER_CAPTION_HEIGHT / 2.0 };
        draw_mark(context, center, MarkLook::Rest, palette)?;
        let ink = if self.active { palette.text_secondary } else { palette.text_tertiary };
        let cells = caption_cells(bounds.width());
        let title = LogicalRect { left: TITLE_LEFT, right: cells[0].left - 8.0, ..bounds };
        context.draw_text(self.title(), TextStyle::Caption, title, ink, TextAlignment::Leading)?;
        let buttons = [(CaptionGlyph::Minimize, Target::Minimize), (CaptionGlyph::Close, Target::Close)];
        for (cell, (glyph, target)) in cells.into_iter().zip(buttons) {
            let state = CaptionButtonState {
                hovered: self.hover == Some(target),
                pressed: self.pressed == Some(target),
                active: self.active,
            };
            draw_caption_button(context, palette, cell, glyph, state)?;
            self.hits.push((cell, target));
        }
        let scale = context.dpi_scale();
        let foot = LogicalRect {
            top: scale.snap(bounds.bottom) - scale.device_pixel(),
            bottom: scale.snap(bounds.bottom),
            ..bounds
        };
        context.fill_rect(foot, self.divider_ink(palette))
    }

    /// The hairlines' ink: the caption's foot and the footer's top.
    pub(super) fn divider_ink(&self, palette: &Palette) -> crate::render::Color {
        match self.style {
            BarStyle::Premium => palette.stroke_subtle,
            BarStyle::Console => palette.stroke_strong,
        }
    }
}
